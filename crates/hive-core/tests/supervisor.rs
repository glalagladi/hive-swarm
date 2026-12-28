use std::path::{Path, PathBuf};
use std::time::Duration;

use hive_core::{
    AgentRole, AgentSpec, ApprovalMode, CommandSpec, HiveError, Provider, Run, SidecarConfig,
    Storage, Supervisor, Worker, WorkerStatus,
};
use uuid::Uuid;

struct Fixture {
    _temp: tempfile::TempDir,
    database: PathBuf,
    storage: Storage,
    supervisor: Supervisor,
    run: Run,
    workspace: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("hive.db");
        let storage = Storage::open(&database).unwrap();
        let run = storage.create_run("test task", temp.path(), None).unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../sidecar/tests/fake_sidecar.py")
            .canonicalize()
            .unwrap();
        let supervisor = Supervisor::new(
            storage.clone(),
            database.clone(),
            SidecarConfig::python(&script),
        );
        let workspace = temp.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        Self {
            _temp: temp,
            database,
            storage,
            supervisor,
            run,
            workspace,
        }
    }

    fn spec(&self, name: &str, prompt: &str) -> AgentSpec {
        AgentSpec {
            run_id: self.run.id,
            name: name.into(),
            role: AgentRole::Worker,
            model: "fake-model".into(),
            provider: Provider::Mistral,
            base_url: None,
            instructions: "Follow the test instructions".into(),
            initial_prompt: prompt.into(),
            workspace: self.workspace.clone(),
            ownership: vec!["src".into()],
            allowed_commands: vec![CommandSpec::new("cargo", vec!["test".into()])],
            approval_mode: ApprovalMode::Auto,
            read_only: false,
            database_path: self.database.clone(),
            max_command_seconds: 10,
            branch: None,
        }
    }

    async fn spawn(&self, name: &str, prompt: &str) -> Worker {
        self.supervisor
            .spawn_agent(self.spec(name, prompt))
            .await
            .unwrap()
    }

    async fn wait_for_session(&self, worker_id: Uuid) -> Worker {
        let started = tokio::time::Instant::now();
        loop {
            let worker = self.storage.get_worker(worker_id).unwrap();
            if worker.session_id.is_some() {
                return worker;
            }
            assert!(started.elapsed() < Duration::from_secs(5));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn wait_for_event(&self, worker_id: Uuid, needle: &str) {
        let started = tokio::time::Instant::now();
        loop {
            let events = self.storage.list_events(worker_id, 100).unwrap();
            if events.iter().any(|event| {
                serde_json::to_string(&event.payload)
                    .unwrap()
                    .contains(needle)
            }) {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "missing event: {needle}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

#[tokio::test]
async fn spawns_and_closes_worker_idempotently() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "finish").await;
    let finished = fixture
        .supervisor
        .wait_for_terminal(worker.id, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(finished.status, WorkerStatus::Idle);
    assert!(finished.session_id.is_some());
    let spec: serde_json::Value = serde_json::from_str(&finished.spec_json).unwrap();
    assert_eq!(spec["max_command_seconds"], 10);
    fixture.supervisor.close(worker.id).await.unwrap();
    fixture.supervisor.close(worker.id).await.unwrap();
    assert_eq!(
        fixture.storage.get_worker(worker.id).unwrap().status,
        WorkerStatus::Closed
    );
}

#[tokio::test]
async fn messages_and_interrupts_worker() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "wait").await;
    fixture.wait_for_session(worker.id).await;
    fixture.supervisor.interrupt(worker.id).await.unwrap();
    let interrupted = fixture
        .supervisor
        .wait_for_terminal(worker.id, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(interrupted.status, WorkerStatus::Idle);
    fixture
        .supervisor
        .message(worker.id, "hello")
        .await
        .unwrap();
    fixture
        .supervisor
        .wait_for_terminal(worker.id, Duration::from_secs(5))
        .await
        .unwrap();
    fixture.wait_for_event(worker.id, "hello").await;
    fixture.supervisor.close(worker.id).await.unwrap();
}

#[tokio::test]
async fn routes_board_mentions_to_active_worker() {
    let fixture = Fixture::new();
    let first = fixture.spawn("first", "finish").await;
    let second = fixture.spawn("second", "wait").await;
    fixture
        .supervisor
        .wait_for_terminal(first.id, Duration::from_secs(5))
        .await
        .unwrap();
    fixture.wait_for_session(second.id).await;
    fixture
        .supervisor
        .message(first.id, "publish:second:hello from first")
        .await
        .unwrap();
    fixture.wait_for_event(second.id, "hello from first").await;
    let events = fixture.storage.list_events(second.id, 100).unwrap();
    assert!(events.iter().any(|event| {
        event.kind == "agent_event"
            && serde_json::to_string(&event.payload)
                .unwrap()
                .contains("hello from first")
    }));
    fixture.supervisor.close_all().await.unwrap();
}

#[tokio::test]
async fn records_board_mentions_without_waking_idle_worker() {
    let fixture = Fixture::new();
    let first = fixture.spawn("first", "finish").await;
    let second = fixture.spawn("second", "finish").await;
    fixture
        .supervisor
        .wait_for_terminal(first.id, Duration::from_secs(5))
        .await
        .unwrap();
    fixture
        .supervisor
        .wait_for_terminal(second.id, Duration::from_secs(5))
        .await
        .unwrap();
    fixture
        .supervisor
        .message(first.id, "publish:second:hello from first")
        .await
        .unwrap();
    fixture.wait_for_event(second.id, "hello from first").await;
    let posts = fixture
        .storage
        .list_board_posts(fixture.run.id, 10)
        .unwrap();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].content, "hello from first");
    assert_eq!(posts[0].mentions, vec!["second"]);
    let events = fixture.storage.list_events(second.id, 100).unwrap();
    assert!(events.iter().any(|event| event.kind == "board_mention"));
    assert!(!events.iter().any(|event| {
        event.kind == "agent_event"
            && serde_json::to_string(&event.payload)
                .unwrap()
                .contains("hello from first")
    }));
    assert_eq!(
        fixture.storage.get_worker(second.id).unwrap().status,
        WorkerStatus::Idle
    );
    fixture.supervisor.close_all().await.unwrap();
}

#[tokio::test]
async fn marks_unexpected_sidecar_exit_as_failed() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "exit").await;
    let failed = fixture
        .supervisor
        .wait_for_terminal(worker.id, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(failed.status, WorkerStatus::Failed);
    fixture.supervisor.close(worker.id).await.unwrap();
}

#[tokio::test]
async fn times_out_waiting_for_busy_worker() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "wait").await;
    let result = fixture
        .supervisor
        .wait_for_terminal(worker.id, Duration::from_millis(100))
        .await;
    assert!(matches!(result, Err(HiveError::WaitTimeout(_))));
    fixture.supervisor.close(worker.id).await.unwrap();
}

#[tokio::test]
async fn rejects_duplicate_worker_names() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "finish").await;
    let result = fixture
        .supervisor
        .spawn_agent(fixture.spec("worker-one", "finish"))
        .await;
    assert!(result.is_err());
    fixture.supervisor.close(worker.id).await.unwrap();
}

#[tokio::test]
async fn forwards_approval_answers() {
    let fixture = Fixture::new();
    let worker = fixture.spawn("worker-one", "wait").await;
    fixture.wait_for_session(worker.id).await;
    fixture
        .supervisor
        .answer(
            worker.id,
            "turn-one",
            "callback-one",
            false,
            Some("not yet"),
        )
        .await
        .unwrap();
    fixture.wait_for_event(worker.id, "answered").await;
    fixture.supervisor.close(worker.id).await.unwrap();
}

#[tokio::test]
async fn coordinator_repairs_rejected_plans_and_saves_the_result() {
    let fixture = Fixture::new();
    let plan = hive_core::operations::coordinate(
        &fixture.supervisor,
        &fixture.storage,
        &fixture.run,
        hive_core::operations::CoordinateOptions {
            database: fixture.database.clone(),
            model: "fake-model".into(),
            task: "needs-repair".into(),
            timeout: Duration::from_secs(5),
            close_after: true,
        },
    )
    .await
    .unwrap();

    assert_eq!(plan.task, "repaired task");
    assert_eq!(plan.workers.len(), 1);
    let run = fixture.storage.get_run(fixture.run.id).unwrap();
    assert_eq!(run.status, "planned");
    assert!(run.plan_json.unwrap().contains("repaired task"));
    let workers = fixture.storage.list_workers(fixture.run.id).unwrap();
    assert_eq!(workers[0].status, WorkerStatus::Closed);
    let spec: AgentSpec = serde_json::from_str(&workers[0].spec_json).unwrap();
    assert!(spec.instructions.contains("including uuidgen"));
    assert!(
        spec.instructions
            .contains("cargo metadata --no-deps --format-version 1")
    );
    let events = fixture.storage.list_events(workers[0].id, 100).unwrap();
    let rejections: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "plan_rejected")
        .collect();
    assert_eq!(rejections.len(), 1);
    assert!(
        rejections[0]
            .payload
            .get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap()
            .contains("uuidgen")
    );
}

#[tokio::test]
async fn coordinator_retries_are_bounded_and_close_the_worker() {
    let fixture = Fixture::new();
    let error = hive_core::operations::coordinate(
        &fixture.supervisor,
        &fixture.storage,
        &fixture.run,
        hive_core::operations::CoordinateOptions {
            database: fixture.database.clone(),
            model: "fake-model".into(),
            task: "always-invalid".into(),
            timeout: Duration::from_secs(5),
            close_after: true,
        },
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("uuidgen"));
    let workers = fixture.storage.list_workers(fixture.run.id).unwrap();
    assert_eq!(workers[0].status, WorkerStatus::Closed);
    let events = fixture.storage.list_events(workers[0].id, 100).unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|event| event.kind == "plan_rejected")
            .count(),
        3
    );
}
