use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::process::Command;
use uuid::Uuid;

use crate::error::{HiveError, Result};
use crate::git::verify_commands;
use crate::model::{
    AgentRole, AgentSpec, ApprovalMode, BoardPost, CommandSpec, EventRecord, Plan, Provider, Run,
    VerificationRecord, Worker, WorkerStatus,
};
use crate::plan::{COMMAND_ALLOWLIST, normalize_plan, validate_spec};
use crate::storage::Storage;
use crate::supervisor::Supervisor;

#[derive(Debug, Clone, Serialize)]
pub struct RunDetail {
    pub run: Run,
    pub workers: Vec<Worker>,
    pub board: Vec<BoardPost>,
    pub verifications: Vec<VerificationRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffReview {
    pub base_commit: String,
    pub stat: String,
    pub diff: String,
    pub status: String,
}

pub fn run_detail(storage: &Storage, run_id: Uuid) -> Result<RunDetail> {
    Ok(RunDetail {
        run: storage.get_run(run_id)?,
        workers: storage.list_workers(run_id)?,
        board: storage.list_board_posts(run_id, 200)?,
        verifications: storage.list_verifications(run_id, 50)?,
    })
}

pub fn run_root(run_id: Uuid) -> PathBuf {
    std::env::temp_dir()
        .join("hive-swarm")
        .join(run_id.to_string())
}

#[derive(Debug, Clone)]
pub struct CoordinateOptions {
    pub database: PathBuf,
    pub model: String,
    pub task: String,
    pub timeout: Duration,
    pub close_after: bool,
}

const MAX_PLAN_ATTEMPTS: usize = 3;

pub async fn coordinate(
    supervisor: &Supervisor,
    storage: &Storage,
    run: &Run,
    options: CoordinateOptions,
) -> Result<Plan> {
    let spec = AgentSpec {
        run_id: run.id,
        name: "coordinator".into(),
        role: AgentRole::Coordinator,
        model: options.model.clone(),
        provider: Provider::Mistral,
        base_url: None,
        instructions: format!(
            "You are the Cattle Swarm coordinator. Inspect the repository and return only a structured plan. Divide work into at most eight named workers with disjoint relative ownership paths. Every worker needs a focused objective, measurable done criteria, and only the allowlisted commands it needs. {COMMAND_ALLOWLIST} Use lowercase names with hyphens. Never assign .git, .hive, absolute paths, or parent paths. Include at least one deterministic verification command. Prefer independent crates, packages, or files. Do not edit files. After the plan is accepted, use the shared board to coordinate mentions and report evidence."
        ),
        initial_prompt: format!(
            "Repository task:\n{}\n\nInspect SPEC.md, Cargo.toml files, and source tests when present. Assign independent workers and package-scoped Cargo test commands where possible. The final verification must run cargo test --workspace for Rust fixtures.",
            options.task
        ),
        workspace: run.repository.clone(),
        ownership: vec![],
        allowed_commands: vec![],
        approval_mode: ApprovalMode::Auto,
        read_only: true,
        database_path: options.database.clone(),
        max_command_seconds: 120,
        branch: None,
    };
    validate_spec(&spec)?;
    let worker = supervisor.spawn_agent(spec).await?;
    let result: Result<Plan> = async {
        let deadline = tokio::time::Instant::now() + options.timeout;
        let mut after_event_id = 0;
        for attempt in 1..=MAX_PLAN_ATTEMPTS {
            let event = wait_for_turn(storage, worker.id, after_event_id, deadline).await?;
            after_event_id = event.id;
            let state = completed_turn_state(&event)?;
            let parsed = state_output(&state)
                .and_then(|output| serde_json::from_value(output).map_err(HiveError::from))
                .and_then(|plan: Plan| normalize_plan(&plan));
            match parsed {
                Ok(plan) => {
                    storage.set_run_plan(run.id, &plan)?;
                    storage.update_run_status(run.id, "planned")?;
                    return Ok(plan);
                }
                Err(error) => {
                    storage.record_event(
                        run.id,
                        worker.id,
                        "plan_rejected",
                        json!({"attempt": attempt, "error": error.to_string()}),
                    )?;
                    if attempt == MAX_PLAN_ATTEMPTS {
                        return Err(error);
                    }
                    let feedback = format!(
                        "The coordinator response was rejected: {error}\nReturn only a complete corrected structured plan. {COMMAND_ALLOWLIST}"
                    );
                    supervisor.message(worker.id, &feedback).await?;
                }
            }
        }
        unreachable!()
    }
    .await;
    if options.close_after || result.is_err() {
        let close_result = supervisor.close(worker.id).await;
        if result.is_ok() {
            close_result?;
        }
    }
    result
}

pub async fn integrate_and_verify(
    supervisor: &Supervisor,
    storage: &Storage,
    run_id: Uuid,
    model: &str,
    timeout: Duration,
) -> Result<Value> {
    let run = storage.get_run(run_id)?;
    let plan: Plan = serde_json::from_str(
        &run.plan_json
            .ok_or_else(|| HiveError::InvalidSpec("run has no approved plan".into()))?,
    )?;
    let plan = normalize_plan(&plan)?;
    let workers = wait_for_workers(storage, run_id, timeout).await?;
    let root = run_root(run_id);
    let integration = supervisor.integrate_run(run_id, &root).await?;
    let mut verifier_commands = plan.verification_commands.clone();
    verifier_commands.push(CommandSpec::new("git", vec!["diff".into()]));
    verifier_commands.push(CommandSpec::new(
        "git",
        vec!["status".into(), "--short".into()],
    ));
    verifier_commands.push(CommandSpec::new(
        "git",
        vec!["log".into(), "--oneline".into(), "-10".into()],
    ));
    let spec = AgentSpec {
        run_id,
        name: "verifier".into(),
        role: AgentRole::Verifier,
        model: model.into(),
        provider: Provider::Mistral,
        base_url: None,
        instructions: "You are the independent Cattle Swarm verifier. Review the integrated changes and run every allowlisted verification command once. Do not edit files, weaken tests, skip failures, or run redundant commands. Finish as soon as the evidence is complete. Return only a concise structured report with a summary under 500 characters and at most 10 failures. Never include commit hashes or repeated command output. Set passed to true only when direct command evidence shows every check passed and the implementation satisfies the task. Report exact failures otherwise.".into(),
        initial_prompt: format!(
            "Task: {}\nReview the integrated workspace, recent commits, and shared board. Run each of these commands once:\n{}\nAlso inspect git diff, git status, and git log once. Do not run additional or redundant commands. Return only the concise structured verification report.",
            plan.task,
            verifier_commands
                .iter()
                .map(CommandSpec::display)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        workspace: integration.clone(),
        ownership: vec![],
        allowed_commands: verifier_commands,
        approval_mode: ApprovalMode::Auto,
        read_only: true,
        database_path: supervisor.database_path(),
        max_command_seconds: 120,
        branch: None,
    };
    validate_spec(&spec)?;
    let verifier = supervisor.spawn_agent(spec).await?;
    let verifier_finished = supervisor.wait_for_terminal(verifier.id, timeout).await?;
    let verifier_state = latest_state(storage, verifier.id)?;
    let verifier_report = state_output(&verifier_state).unwrap_or(Value::Null);
    let verification = verify_run(storage, run_id, Duration::from_secs(120)).await?;
    let report_passed = verifier_report
        .get("passed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let passed =
        verification.passed && report_passed && verifier_finished.status == WorkerStatus::Idle;
    Ok(json!({
        "run_id": run_id,
        "passed": passed,
        "integration_workspace": integration,
        "workers": workers,
        "verifier": {
            "worker_id": verifier.id,
            "status": verifier_finished.status,
            "report": verifier_report
        },
        "verification": verification
    }))
}

pub async fn verify_run(
    storage: &Storage,
    run_id: Uuid,
    timeout: Duration,
) -> Result<VerificationRecord> {
    let run = storage.get_run(run_id)?;
    let workspace = run
        .integration_workspace
        .ok_or_else(|| HiveError::InvalidSpec("run has no integration workspace".into()))?;
    let plan_json = run
        .plan_json
        .ok_or_else(|| HiveError::InvalidSpec("run has no plan".into()))?;
    let plan: Plan = serde_json::from_str(&plan_json)?;
    let plan = normalize_plan(&plan)?;
    let results = verify_commands(&workspace, &plan.verification_commands, timeout).await?;
    let record = storage.record_verification(run.id, &results)?;
    storage.update_run_status(
        run.id,
        if record.passed {
            "verified"
        } else {
            "verification_failed"
        },
    )?;
    Ok(record)
}

pub async fn diff_review(storage: &Storage, run_id: Uuid) -> Result<DiffReview> {
    let run = storage.get_run(run_id)?;
    let workspace = run
        .integration_workspace
        .ok_or_else(|| HiveError::InvalidSpec("run has no integration workspace".into()))?;
    let base = run
        .base_commit
        .ok_or_else(|| HiveError::InvalidSpec("run has no base commit".into()))?;
    let range = format!("{base}...HEAD");
    let stat = git_text(
        &workspace,
        &["diff", "--stat", "--no-ext-diff", "--no-textconv", &range],
    )
    .await?;
    let diff = git_text(
        &workspace,
        &["diff", "--no-ext-diff", "--no-textconv", &range],
    )
    .await?;
    let status = git_text(&workspace, &["status", "--short"]).await?;
    Ok(DiffReview {
        base_commit: base,
        stat,
        diff: truncate(&diff, 500_000),
        status,
    })
}

async fn wait_for_turn(
    storage: &Storage,
    worker_id: Uuid,
    after_event_id: i64,
    deadline: tokio::time::Instant,
) -> Result<EventRecord> {
    loop {
        let events = storage.list_events(worker_id, 200)?;
        if let Some(event) = events
            .iter()
            .rev()
            .find(|event| event.id > after_event_id && event.kind == "turn_finished")
        {
            return Ok(event.clone());
        }
        let worker = storage.get_worker(worker_id)?;
        if matches!(worker.status, WorkerStatus::Failed | WorkerStatus::Closed) {
            return Err(HiveError::Sidecar(format!(
                "coordinator ended with status {:?}",
                worker.status
            )));
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(HiveError::WaitTimeout(worker.name));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn completed_turn_state(event: &EventRecord) -> Result<Value> {
    let outcome = event
        .payload
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("Unknown");
    if outcome != "Completed" {
        return Err(HiveError::Sidecar(format!(
            "coordinator ended with outcome {outcome}"
        )));
    }
    event
        .payload
        .get("state")
        .cloned()
        .ok_or_else(|| HiveError::Sidecar("turn finished without state".into()))
}

pub fn latest_state(storage: &Storage, worker_id: Uuid) -> Result<Value> {
    let events = storage.list_events(worker_id, 200)?;
    for event in events.iter().rev() {
        if event.kind == "turn_finished"
            && event.payload.get("outcome").and_then(Value::as_str) == Some("Completed")
        {
            return event
                .payload
                .get("state")
                .cloned()
                .ok_or_else(|| HiveError::Sidecar("turn finished without state".into()));
        }
    }
    Err(HiveError::Sidecar("no completed turn found".into()))
}

pub fn state_output(state: &Value) -> Result<Value> {
    if let Some(output) = state.get("output").filter(|value| !value.is_null()) {
        return Ok(output.clone());
    }
    if let Some(text) = state.get("text").and_then(Value::as_str) {
        return Ok(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into())));
    }
    Err(HiveError::Sidecar(
        "completed turn has no structured output".into(),
    ))
}

async fn wait_for_workers(
    storage: &Storage,
    run_id: Uuid,
    timeout: Duration,
) -> Result<Vec<Worker>> {
    let started = tokio::time::Instant::now();
    loop {
        let workers: Vec<Worker> = storage
            .list_workers(run_id)?
            .into_iter()
            .filter(|worker| worker.role == AgentRole::Worker)
            .collect();
        if workers.is_empty() {
            return Err(HiveError::InvalidSpec("run has no workers".into()));
        }
        if workers.iter().all(|worker| {
            matches!(
                worker.status,
                WorkerStatus::Idle | WorkerStatus::Failed | WorkerStatus::Closed
            )
        }) {
            if let Some(worker) = workers
                .iter()
                .find(|worker| worker.status != WorkerStatus::Idle)
            {
                return Err(HiveError::Sidecar(format!(
                    "worker {} ended with status {:?}",
                    worker.name, worker.status
                )));
            }
            return Ok(workers);
        }
        if started.elapsed() >= timeout {
            return Err(HiveError::WaitTimeout(run_id.to_string()));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn git_text(workspace: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await?;
    if !output.status.success() {
        return Err(HiveError::Git(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn truncate(value: &str, limit: usize) -> String {
    if value.len() <= limit {
        return value.into();
    }
    let mut boundary = limit;
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    format!("{}\n[diff truncated]", &value[..boundary])
}
