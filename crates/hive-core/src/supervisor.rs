use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdout, Command};
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::{HiveError, Result};
use crate::git::{WorkerChanges, create_worktree, integrate_workers};
use crate::model::{AgentRole, AgentSpec, ApprovalMode, Plan, Provider, Run, Worker, WorkerStatus};
use crate::plan::{normalize_plan, validate_spec};
use crate::storage::Storage;

#[derive(Debug, Clone)]
pub struct SidecarConfig {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_directory: PathBuf,
}

impl SidecarConfig {
    pub fn uv(sidecar_directory: &Path) -> Self {
        Self {
            program: PathBuf::from("uv"),
            args: vec![
                "run".into(),
                "--project".into(),
                sidecar_directory.to_string_lossy().into_owned(),
                "python".into(),
                "-m".into(),
                "hive_sidecar".into(),
            ],
            working_directory: sidecar_directory.into(),
        }
    }

    pub fn python(script: &Path) -> Self {
        Self {
            program: PathBuf::from("python3"),
            args: vec![script.to_string_lossy().into_owned()],
            working_directory: script.parent().unwrap_or(Path::new(".")).into(),
        }
    }

    pub fn installed(sidecar_directory: &Path) -> Self {
        let python = sidecar_directory.join(".venv/bin/python");
        if python.is_file() {
            Self {
                program: python,
                args: vec!["-m".into(), "hive_sidecar".into()],
                working_directory: sidecar_directory.into(),
            }
        } else {
            Self::uv(sidecar_directory)
        }
    }
}

#[derive(Debug, Clone)]
pub struct SupervisorEvent {
    pub worker_id: Uuid,
    pub kind: String,
    pub payload: Value,
}

#[derive(Clone)]
pub struct RuntimeOptions {
    provider: Option<Provider>,
    model: String,
    base_url: Option<String>,
    api_key: Option<Zeroizing<String>>,
    command_timeout: Option<u64>,
}

impl RuntimeOptions {
    pub fn new(
        provider: Provider,
        model: String,
        base_url: Option<String>,
        api_key: Option<String>,
        command_timeout: u64,
    ) -> Self {
        Self {
            provider: Some(provider),
            model,
            base_url,
            api_key: api_key.map(Zeroizing::new),
            command_timeout: Some(command_timeout),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        Self {
            provider: None,
            model: "mistral-large-latest".into(),
            base_url: None,
            api_key: None,
            command_timeout: None,
        }
    }
}

impl std::fmt::Debug for RuntimeOptions {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeOptions")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("command_timeout", &self.command_timeout)
            .finish()
    }
}

#[derive(Clone)]
pub struct Supervisor {
    inner: Arc<Inner>,
}

struct Inner {
    storage: Storage,
    database_path: PathBuf,
    sidecar: SidecarConfig,
    runtime: RuntimeOptions,
    handles: Mutex<HashMap<Uuid, WorkerHandle>>,
    events: broadcast::Sender<SupervisorEvent>,
}

#[derive(Clone)]
struct WorkerHandle {
    command_tx: mpsc::Sender<Value>,
    child: Arc<tokio::sync::Mutex<Child>>,
    closing: Arc<AtomicBool>,
}

impl Supervisor {
    pub fn new(storage: Storage, database_path: PathBuf, sidecar: SidecarConfig) -> Self {
        Self::with_runtime(storage, database_path, sidecar, RuntimeOptions::default())
    }

    pub fn with_runtime(
        storage: Storage,
        database_path: PathBuf,
        sidecar: SidecarConfig,
        runtime: RuntimeOptions,
    ) -> Self {
        let (events, _) = broadcast::channel(1024);
        Self {
            inner: Arc::new(Inner {
                storage,
                database_path,
                sidecar,
                runtime,
                handles: Mutex::new(HashMap::new()),
                events,
            }),
        }
    }

    pub fn storage(&self) -> Storage {
        self.inner.storage.clone()
    }

    pub fn database_path(&self) -> PathBuf {
        self.inner.database_path.clone()
    }

    pub fn model(&self) -> &str {
        self.inner.runtime.model()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SupervisorEvent> {
        self.inner.events.subscribe()
    }

    pub async fn spawn_agent(&self, spec: AgentSpec) -> Result<Worker> {
        self.inner.storage.get_run(spec.run_id)?;
        let workspace = std::fs::canonicalize(&spec.workspace)?;
        if !workspace.is_dir() {
            return Err(HiveError::InvalidSpec(format!(
                "workspace is not a directory: {}",
                workspace.display()
            )));
        }
        let mut spec = spec;
        spec.workspace = workspace;
        if let Some(provider) = self.inner.runtime.provider {
            spec.provider = provider;
            spec.base_url = self.inner.runtime.base_url.clone();
        }
        if let Some(command_timeout) = self.inner.runtime.command_timeout {
            spec.max_command_seconds = command_timeout;
        }
        validate_spec(&spec)?;
        let id = Uuid::new_v4();
        self.inner.storage.insert_worker(id, &spec)?;

        let mut command = Command::new(&self.inner.sidecar.program);
        command
            .args(&self.inner.sidecar.args)
            .current_dir(&self.inner.sidecar.working_directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .env("PYTHONUNBUFFERED", "1");
        configure_provider_environment(
            &mut command,
            spec.provider,
            self.inner.runtime.api_key.as_ref().map(|key| key.as_str()),
        );
        let mut child = command.spawn().map_err(|error| {
            HiveError::Sidecar(format!(
                "could not start {}: {error}",
                self.inner.sidecar.program.display()
            ))
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| HiveError::Sidecar("sidecar stdin was not captured".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| HiveError::Sidecar("sidecar stdout was not captured".into()))?;
        let child = Arc::new(tokio::sync::Mutex::new(child));
        let closing = Arc::new(AtomicBool::new(false));
        let (command_tx, command_rx) = mpsc::channel(64);
        tokio::spawn(write_commands(stdin, command_rx));

        let handle = WorkerHandle {
            command_tx: command_tx.clone(),
            child,
            closing: closing.clone(),
        };
        self.inner
            .handles
            .lock()
            .map_err(|_| HiveError::Sidecar("worker handle lock was poisoned".into()))?
            .insert(id, handle);

        if let Err(error) = command_tx.send(serde_json::to_value(&spec)?).await {
            self.inner
                .handles
                .lock()
                .ok()
                .map(|mut handles| handles.remove(&id));
            return Err(HiveError::Sidecar(format!(
                "could not configure sidecar: {error}"
            )));
        }
        tokio::spawn(read_messages(
            Arc::downgrade(&self.inner),
            id,
            spec.run_id,
            stdout,
            closing,
        ));
        self.inner.storage.get_worker(id)
    }

    pub async fn spawn_plan_workers(
        &self,
        run: &Run,
        plan: &Plan,
        work_root: &Path,
        model: &str,
        approval_mode: ApprovalMode,
    ) -> Result<Vec<Worker>> {
        let normalized = normalize_plan(plan)?;
        let plan = &normalized;
        std::fs::create_dir_all(work_root)?;
        self.inner.storage.update_run_status(run.id, "running")?;
        let mut spawned = Vec::with_capacity(plan.workers.len());
        for worker in &plan.workers {
            let branch = format!("hive/{}/{}", run.id, worker.name);
            let workspace = work_root.join(&worker.name);
            create_worktree(&run.repository, &branch, &workspace).await?;
            let command_list = worker
                .allowed_commands
                .iter()
                .map(|command| command.display())
                .collect::<Vec<_>>()
                .join("\n");
            let ownership = worker.ownership.join(", ");
            let initial_prompt = format!(
                "Task: {}\nObjective: {}\nOwned paths: {}\nDone when: {}\nAllowed commands:\n{}\nWork only in your owned paths. Use hive_read_file and hive_list_files to inspect the repository. Use hive_post_board for progress and results, and hive_read_board when you need shared context. Do not use git commit or git push.",
                plan.task, worker.objective, ownership, worker.done_criteria, command_list
            );
            let spec = AgentSpec {
                run_id: run.id,
                name: worker.name.clone(),
                role: AgentRole::Worker,
                model: model.into(),
                provider: Provider::Mistral,
                base_url: None,
                instructions: format!(
                    "You are the {} worker in a Cattle Swarm. Implement only the assigned objective. Keep changes inside the owned paths. Run only allowlisted commands. Report evidence, not assumptions.",
                    worker.role
                ),
                initial_prompt,
                workspace,
                ownership: worker.ownership.clone(),
                allowed_commands: worker.allowed_commands.clone(),
                approval_mode,
                read_only: false,
                database_path: self.inner.database_path.clone(),
                max_command_seconds: 120,
                branch: Some(branch),
            };
            spawned.push(self.spawn_agent(spec).await?);
        }
        Ok(spawned)
    }

    pub async fn send_command(&self, worker_id: Uuid, mut command: Value) -> Result<()> {
        let worker = self.inner.storage.get_worker(worker_id)?;
        if matches!(worker.status, WorkerStatus::Closed) {
            return Err(HiveError::WorkerClosed(worker.name));
        }
        let handle = self
            .inner
            .handles
            .lock()
            .map_err(|_| HiveError::Sidecar("worker handle lock was poisoned".into()))?
            .get(&worker_id)
            .cloned()
            .ok_or_else(|| HiveError::WorkerNotFound(worker_id.to_string()))?;
        if let Some(object) = command.as_object_mut() {
            object
                .entry("command_id")
                .or_insert_with(|| Value::String(Uuid::new_v4().to_string()));
        }
        handle
            .command_tx
            .send(command)
            .await
            .map_err(|_| HiveError::Sidecar("sidecar command channel is closed".into()))
    }

    pub async fn message(&self, worker_id: Uuid, content: &str) -> Result<()> {
        if content.trim().is_empty() {
            return Err(HiveError::InvalidSpec("message is empty".into()));
        }
        self.send_command(worker_id, json!({"type": "message", "content": content}))
            .await
    }

    pub async fn interrupt(&self, worker_id: Uuid) -> Result<()> {
        self.send_command(worker_id, json!({"type": "interrupt"}))
            .await
    }

    pub async fn answer(
        &self,
        worker_id: Uuid,
        turn_id: &str,
        callback_id: &str,
        allow: bool,
        reason: Option<&str>,
    ) -> Result<()> {
        self.send_command(
            worker_id,
            json!({
                "type": "answer",
                "turn_id": turn_id,
                "callback_id": callback_id,
                "allow": allow,
                "reason": reason
            }),
        )
        .await
    }

    pub async fn close(&self, worker_id: Uuid) -> Result<()> {
        let handle = self
            .inner
            .handles
            .lock()
            .map_err(|_| HiveError::Sidecar("worker handle lock was poisoned".into()))?
            .get(&worker_id)
            .cloned();
        let Some(handle) = handle else {
            let worker = self.inner.storage.get_worker(worker_id)?;
            if worker.status != WorkerStatus::Closed {
                self.inner
                    .storage
                    .update_worker_status(worker_id, WorkerStatus::Closed)?;
            }
            return Ok(());
        };
        if handle.closing.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let worker = self.inner.storage.get_worker(worker_id)?;
        self.inner
            .storage
            .update_worker_status(worker_id, WorkerStatus::Closing)?;
        let _ = handle
            .command_tx
            .send(json!({"type": "close", "command_id": Uuid::new_v4().to_string()}))
            .await;
        let wait_result = tokio::time::timeout(Duration::from_secs(10), async {
            handle.child.lock().await.wait().await
        })
        .await;
        if wait_result.is_err() {
            let _ = handle.child.lock().await.kill().await;
        }
        self.inner
            .storage
            .update_worker_status(worker_id, WorkerStatus::Closed)?;
        self.inner.storage.record_event(
            worker.run_id,
            worker_id,
            "supervisor_closed",
            json!({"worker": worker.name}),
        )?;
        self.inner
            .handles
            .lock()
            .ok()
            .map(|mut handles| handles.remove(&worker_id));
        Ok(())
    }

    pub async fn close_all(&self) -> Result<()> {
        let ids: Vec<Uuid> = self
            .inner
            .handles
            .lock()
            .map_err(|_| HiveError::Sidecar("worker handle lock was poisoned".into()))?
            .keys()
            .copied()
            .collect();
        for id in ids {
            self.close(id).await?;
        }
        Ok(())
    }

    pub async fn wait_for_terminal(&self, worker_id: Uuid, timeout: Duration) -> Result<Worker> {
        let started = tokio::time::Instant::now();
        loop {
            let worker = self.inner.storage.get_worker(worker_id)?;
            if matches!(
                worker.status,
                WorkerStatus::Idle | WorkerStatus::Failed | WorkerStatus::Closed
            ) {
                return Ok(worker);
            }
            if started.elapsed() >= timeout {
                return Err(HiveError::WaitTimeout(worker.name));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    pub async fn wait_for_run(&self, run_id: Uuid, timeout: Duration) -> Result<Vec<Worker>> {
        let started = tokio::time::Instant::now();
        loop {
            let workers = self.inner.storage.list_workers(run_id)?;
            if !workers.is_empty()
                && workers.iter().all(|worker| {
                    matches!(
                        worker.status,
                        WorkerStatus::Idle | WorkerStatus::Failed | WorkerStatus::Closed
                    )
                })
            {
                return Ok(workers);
            }
            if started.elapsed() >= timeout {
                return Err(HiveError::WaitTimeout(run_id.to_string()));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn integrate_run(&self, run_id: Uuid, work_root: &Path) -> Result<PathBuf> {
        let run = self.inner.storage.get_run(run_id)?;
        let workers = self.inner.storage.list_workers(run_id)?;
        let mut changes = Vec::new();
        for worker in workers
            .iter()
            .filter(|worker| worker.role == AgentRole::Worker)
        {
            let spec: AgentSpec = serde_json::from_str(&worker.spec_json)?;
            let branch = worker
                .branch
                .clone()
                .ok_or_else(|| HiveError::Git(format!("worker {} has no branch", worker.name)))?;
            changes.push(WorkerChanges {
                name: worker.name.clone(),
                workspace: worker.workspace.clone(),
                branch,
                ownership: spec.ownership,
            });
        }
        let integration = work_root.join("integration");
        let branch = format!("hive/{}/integration", run.id);
        integrate_workers(&run.repository, &integration, &branch, &changes).await?;
        self.inner
            .storage
            .set_integration_workspace(run.id, &integration)?;
        Ok(integration)
    }
}

fn configure_provider_environment(
    command: &mut Command,
    provider: Provider,
    api_key: Option<&str>,
) {
    command.env_remove("HIVE_LLAMA_CPP_API_KEY");
    match provider {
        Provider::Mistral => {
            if let Some(api_key) = api_key {
                command.env("MISTRAL_API_KEY", api_key);
            }
        }
        Provider::Ollama => {
            command
                .env_remove("MISTRAL_API_KEY")
                .env_remove("OPENAI_API_KEY");
        }
        Provider::LlamaCpp => {
            command
                .env_remove("MISTRAL_API_KEY")
                .env_remove("OPENAI_API_KEY")
                .env("HIVE_LLAMA_CPP_API_KEY", api_key.unwrap_or("local-only"));
        }
    }
}

async fn write_commands(
    mut stdin: tokio::process::ChildStdin,
    mut commands: mpsc::Receiver<Value>,
) {
    while let Some(command) = commands.recv().await {
        let Ok(mut encoded) = serde_json::to_vec(&command) else {
            break;
        };
        encoded.push(b'\n');
        if stdin.write_all(&encoded).await.is_err() || stdin.flush().await.is_err() {
            break;
        }
    }
}

async fn read_messages(
    inner: Weak<Inner>,
    worker_id: Uuid,
    run_id: Uuid,
    stdout: ChildStdout,
    closing: Arc<AtomicBool>,
) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Some(inner) = inner.upgrade() else {
            break;
        };
        let payload: Value = match serde_json::from_str(&line) {
            Ok(payload) => payload,
            Err(error) => {
                let _ = inner.storage.record_event(
                    run_id,
                    worker_id,
                    "invalid_sidecar_message",
                    json!({"error": error.to_string()}),
                );
                continue;
            }
        };
        if let Err(error) = handle_message(&inner, worker_id, run_id, payload).await {
            let _ = inner.storage.record_event(
                run_id,
                worker_id,
                "supervisor_error",
                json!({"error": error.to_string()}),
            );
        }
    }
    let Some(inner) = inner.upgrade() else {
        return;
    };
    if !closing.load(Ordering::SeqCst) {
        let _ = inner
            .storage
            .update_worker_status(worker_id, WorkerStatus::Failed);
        let _ = inner.storage.record_event(
            run_id,
            worker_id,
            "sidecar_exited",
            json!({"expected": false}),
        );
    }
}

async fn handle_message(
    inner: &Arc<Inner>,
    worker_id: Uuid,
    run_id: Uuid,
    payload: Value,
) -> Result<()> {
    let kind = payload
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    inner
        .storage
        .record_event(run_id, worker_id, &kind, payload.clone())?;
    let _ = inner.events.send(SupervisorEvent {
        worker_id,
        kind: kind.clone(),
        payload: payload.clone(),
    });
    match kind.as_str() {
        "ready" => {
            if let Some(session_id) = payload.get("session_id").and_then(Value::as_str) {
                inner.storage.set_session_id(worker_id, session_id)?;
            }
            inner
                .storage
                .update_worker_status(worker_id, WorkerStatus::Running)?;
        }
        "agent_event" => {
            let event_type = payload
                .get("event")
                .and_then(|event| event.get("event_type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            match event_type {
                "TurnStarted" => {
                    inner
                        .storage
                        .update_worker_status(worker_id, WorkerStatus::Running)?;
                }
                "CallbackOpened" => {
                    inner
                        .storage
                        .update_worker_status(worker_id, WorkerStatus::Waiting)?;
                }
                "CallbackResolved" => {
                    inner
                        .storage
                        .update_worker_status(worker_id, WorkerStatus::Running)?;
                }
                _ => {}
            }
        }
        "turn_finished" => {
            let outcome = payload
                .get("outcome")
                .and_then(Value::as_str)
                .unwrap_or("Unknown");
            let status = match outcome {
                "Failed" => WorkerStatus::Failed,
                "Blocked" => WorkerStatus::Waiting,
                _ => WorkerStatus::Idle,
            };
            inner.storage.update_worker_status(worker_id, status)?;
        }
        "board_post" => {
            route_board_post(inner, worker_id, run_id, &payload).await?;
        }
        "error" => {
            if payload
                .get("fatal")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                inner
                    .storage
                    .update_worker_status(worker_id, WorkerStatus::Failed)?;
            }
        }
        "closed" => {
            inner
                .storage
                .update_worker_status(worker_id, WorkerStatus::Closed)?;
        }
        _ => {}
    }
    Ok(())
}

async fn route_board_post(
    inner: &Arc<Inner>,
    author_id: Uuid,
    run_id: Uuid,
    payload: &Value,
) -> Result<()> {
    let author = payload
        .get("author")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let content = payload.get("content").and_then(Value::as_str).unwrap_or("");
    let mentions: Vec<String> = payload
        .get("mentions")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    inner
        .storage
        .add_board_post(run_id, author_id, author, content, &mentions)?;
    let workers = inner.storage.list_workers(run_id)?;
    for worker in workers {
        if worker.id == author_id {
            continue;
        }
        let mentioned = mentions.iter().any(|mention| {
            mention == "all" || mention == &worker.name || format!("@{}", worker.name) == *mention
        });
        if !mentioned {
            continue;
        }
        if worker.status == WorkerStatus::Idle {
            inner.storage.record_event(
                run_id,
                worker.id,
                "board_mention",
                json!({
                    "type": "board_mention",
                    "author": author,
                    "content": content,
                    "mentions": mentions.clone()
                }),
            )?;
            continue;
        }
        let handle = inner
            .handles
            .lock()
            .map_err(|_| HiveError::Sidecar("worker handle lock was poisoned".into()))?
            .get(&worker.id)
            .cloned();
        if let Some(handle) = handle {
            let _ = handle
                .command_tx
                .send(json!({
                    "type": "message",
                    "content": format!("@{}: {}", author, content),
                    "command_id": Uuid::new_v4().to_string()
                }))
                .await;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn environment(provider: Provider, api_key: Option<&str>) -> HashMap<String, Option<String>> {
        let mut command = Command::new("python3");
        configure_provider_environment(&mut command, provider, api_key);
        command
            .as_std()
            .get_envs()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect()
    }

    #[test]
    fn ollama_removes_cloud_and_openai_credentials() {
        let environment = environment(Provider::Ollama, None);
        assert_eq!(environment.get("MISTRAL_API_KEY"), Some(&None));
        assert_eq!(environment.get("OPENAI_API_KEY"), Some(&None));
        assert_eq!(environment.get("HIVE_LLAMA_CPP_API_KEY"), Some(&None));
    }

    #[test]
    fn llama_cpp_uses_only_its_provider_credential() {
        let environment = environment(Provider::LlamaCpp, None);
        assert_eq!(environment.get("MISTRAL_API_KEY"), Some(&None));
        assert_eq!(environment.get("OPENAI_API_KEY"), Some(&None));
        assert_eq!(
            environment.get("HIVE_LLAMA_CPP_API_KEY"),
            Some(&Some("local-only".into()))
        );
    }
}
