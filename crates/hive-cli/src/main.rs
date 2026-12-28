use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::{Parser, Subcommand};
use hive_core::git::verify_commands;
use hive_core::plan::{normalize_plan, validate_spec};
use hive_core::{
    AgentRole, AgentSpec, ApprovalMode, CommandSpec, HiveError, Plan, Provider, Result, Run,
    SidecarConfig, Storage, Supervisor, VerificationRecord, WorkerStatus,
};
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(name = "hive", version)]
struct Cli {
    #[arg(long, default_value = ".", global = true)]
    repo: PathBuf,
    #[arg(long, global = true)]
    state: Option<PathBuf>,
    #[arg(long, global = true)]
    sidecar_dir: Option<PathBuf>,
    #[arg(long, default_value = "mistral-large-latest", global = true)]
    model: String,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Plan {
        #[arg(long)]
        task: String,
        #[arg(long, default_value_t = 300)]
        timeout: u64,
    },
    Smoke {
        #[arg(long)]
        plan: PathBuf,
        #[arg(long, default_value_t = 600)]
        timeout: u64,
    },
    Lifecycle {
        #[arg(long, default_value_t = 120)]
        timeout: u64,
    },
    Status {
        #[arg(long)]
        run: Uuid,
    },
    Events {
        #[arg(long)]
        worker: Uuid,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Board {
        #[arg(long)]
        run: Uuid,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Verify {
        #[arg(long)]
        run: Uuid,
        #[arg(long, default_value_t = 120)]
        timeout: u64,
    },
    Verifications {
        #[arg(long)]
        run: Uuid,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}

struct Context {
    repo: PathBuf,
    database: PathBuf,
    storage: Storage,
    supervisor: Supervisor,
    model: String,
}

impl Context {
    fn new(cli: &Cli) -> Result<Self> {
        let repo = std::fs::canonicalize(&cli.repo)?;
        let database = match &cli.state {
            Some(path) => absolute(path)?,
            None => repo.join(".hive").join("hive.db"),
        };
        if let Some(parent) = database.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let sidecar = match &cli.sidecar_dir {
            Some(path) => std::fs::canonicalize(path)?,
            None => default_sidecar_directory()?,
        };
        let storage = Storage::open(&database)?;
        let supervisor = Supervisor::new(
            storage.clone(),
            database.clone(),
            SidecarConfig::installed(&sidecar),
        );
        Ok(Self {
            repo,
            database,
            storage,
            supervisor,
            model: cli.model.clone(),
        })
    }
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let context = Context::new(&cli)?;
    match cli.command {
        Commands::Plan { task, timeout } => {
            let plan = coordinate(&context, &task, Duration::from_secs(timeout)).await?;
            print(&plan)?;
        }
        Commands::Smoke { plan, timeout } => {
            let plan = read_plan(&plan)?;
            let summary = smoke(&context, &plan, Duration::from_secs(timeout)).await?;
            let passed = summary
                .get("passed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            print(&summary)?;
            if !passed {
                return Err(HiveError::Sidecar("verification gate failed".into()));
            }
        }
        Commands::Lifecycle { timeout } => {
            let summary = lifecycle(&context, Duration::from_secs(timeout)).await?;
            let passed = summary
                .get("passed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            print(&summary)?;
            if !passed {
                return Err(HiveError::Sidecar("lifecycle gate failed".into()));
            }
        }
        Commands::Status { run } => {
            print(&context.storage.list_workers(run)?)?;
        }
        Commands::Events { worker, limit } => {
            print(&context.storage.list_events(worker, limit)?)?;
        }
        Commands::Board { run, limit } => {
            print(&context.storage.list_board_posts(run, limit)?)?;
        }
        Commands::Verify { run, timeout } => {
            let record = verify_run(&context, run, Duration::from_secs(timeout)).await?;
            print(&record)?;
        }
        Commands::Verifications { run, limit } => {
            print(&context.storage.list_verifications(run, limit)?)?;
        }
    }
    Ok(())
}

async fn coordinate(context: &Context, task: &str, timeout: Duration) -> Result<Plan> {
    let run = context.storage.create_run(task, &context.repo, None)?;
    let spec = AgentSpec {
        run_id: run.id,
        name: "coordinator".into(),
        role: AgentRole::Coordinator,
        model: context.model.clone(),
        provider: Provider::Mistral,
        base_url: None,
        instructions: "You are the Cattle Swarm coordinator. Inspect the repository and return only a structured plan. Divide work into at most eight named workers with disjoint relative ownership paths. Every worker needs a focused objective, measurable done criteria, and only the allowlisted commands it needs. Use direct program and args objects, never bash, sh, or shell command strings. Use lowercase names with hyphens. Never assign .git, .hive, absolute paths, or parent paths. Include at least one deterministic verification command. Prefer independent crates, packages, or files. Do not edit files.".into(),
        initial_prompt: format!(
            "Repository task:\n{}\n\nInspect SPEC.md, Cargo.toml files, and source tests when present. Assign independent workers and package-scoped Cargo test commands where possible. The final verification must run cargo test --workspace for Rust fixtures.",
            task
        ),
        workspace: context.repo.clone(),
        ownership: vec![],
        allowed_commands: vec![],
        approval_mode: ApprovalMode::Auto,
        read_only: true,
        database_path: context.database.clone(),
        max_command_seconds: 120,
        branch: None,
    };
    validate_spec(&spec)?;
    let worker = context.supervisor.spawn_agent(spec).await?;
    let result = async {
        let finished = context
            .supervisor
            .wait_for_terminal(worker.id, timeout)
            .await?;
        if finished.status != WorkerStatus::Idle {
            return Err(HiveError::Sidecar(format!(
                "coordinator ended with status {:?}",
                finished.status
            )));
        }
        let state = latest_state(&context.storage, worker.id)?;
        let output = state_output(&state)?;
        let plan: Plan = serde_json::from_value(output)?;
        let plan = normalize_plan(&plan)?;
        context.storage.update_run_status(run.id, "planned")?;
        Ok(plan)
    }
    .await;
    let close_result = context.supervisor.close(worker.id).await;
    let plan = result?;
    close_result?;
    Ok(plan)
}

async fn smoke(context: &Context, plan: &Plan, timeout: Duration) -> Result<Value> {
    let normalized = normalize_plan(plan)?;
    let plan = &normalized;
    let run = context
        .storage
        .create_run(&plan.task, &context.repo, Some(plan))?;
    let result = smoke_run(context, &run, plan, timeout).await;
    let close_result = context.supervisor.close_all().await;
    let summary = result?;
    close_result?;
    Ok(summary)
}

async fn smoke_run(context: &Context, run: &Run, plan: &Plan, timeout: Duration) -> Result<Value> {
    let run_root = std::env::temp_dir()
        .join("hive-swarm")
        .join(run.id.to_string());
    context
        .supervisor
        .spawn_plan_workers(
            run,
            plan,
            &run_root.join("workers"),
            &context.model,
            ApprovalMode::Auto,
        )
        .await?;
    let finished = context.supervisor.wait_for_run(run.id, timeout).await?;
    if let Some(worker) = finished
        .iter()
        .find(|worker| worker.status != WorkerStatus::Idle)
    {
        return Err(HiveError::Sidecar(format!(
            "worker {} ended with status {:?}",
            worker.name, worker.status
        )));
    }
    let integration = context.supervisor.integrate_run(run.id, &run_root).await?;
    let mut verifier_commands = plan.verification_commands.clone();
    verifier_commands.push(CommandSpec::new("git", vec!["diff".into()]));
    verifier_commands.push(CommandSpec::new(
        "git",
        vec!["status".into(), "--short".into()],
    ));
    let verifier_spec = AgentSpec {
        run_id: run.id,
        name: "verifier".into(),
        role: AgentRole::Verifier,
        model: context.model.clone(),
        provider: Provider::Mistral,
        base_url: None,
        instructions: "You are the independent Cattle Swarm verifier. Review the integrated changes and run every allowlisted verification command. Do not edit files, weaken tests, or skip failures. Set passed to true only when direct command evidence shows every check passed and the implementation satisfies the task. Report exact failures otherwise.".into(),
        initial_prompt: format!(
            "Task: {}\nReview the integrated workspace and shared board. Run these commands:\n{}\nAlso inspect git diff and git status. Return the structured verification report.",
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
        database_path: context.database.clone(),
        max_command_seconds: 120,
        branch: None,
    };
    validate_spec(&verifier_spec)?;
    let verifier = context.supervisor.spawn_agent(verifier_spec).await?;
    let verifier_finished = context
        .supervisor
        .wait_for_terminal(verifier.id, timeout)
        .await?;
    let verifier_state = latest_state(&context.storage, verifier.id)?;
    let verifier_report = state_output(&verifier_state).unwrap_or(Value::Null);
    let verification = verify_run(context, run.id, Duration::from_secs(120)).await?;
    let report_passed = verifier_report
        .get("passed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let passed =
        verification.passed && report_passed && verifier_finished.status == WorkerStatus::Idle;
    Ok(json!({
        "run_id": run.id,
        "passed": passed,
        "integration_workspace": integration,
        "workers": finished,
        "verifier": {
            "worker_id": verifier.id,
            "status": verifier_finished.status,
            "report": verifier_report
        },
        "verification": verification
    }))
}

async fn verify_run(
    context: &Context,
    run_id: Uuid,
    timeout: Duration,
) -> Result<VerificationRecord> {
    let run = context.storage.get_run(run_id)?;
    let workspace = run
        .integration_workspace
        .ok_or_else(|| HiveError::InvalidSpec("run has no integration workspace".into()))?;
    let plan_json = run
        .plan_json
        .ok_or_else(|| HiveError::InvalidSpec("run has no plan".into()))?;
    let plan: Plan = serde_json::from_str(&plan_json)?;
    let plan = normalize_plan(&plan)?;
    let results = verify_commands(&workspace, &plan.verification_commands, timeout).await?;
    let record = context.storage.record_verification(run.id, &results)?;
    context.storage.update_run_status(
        run.id,
        if record.passed {
            "verified"
        } else {
            "verification_failed"
        },
    )?;
    Ok(record)
}

async fn lifecycle(context: &Context, timeout: Duration) -> Result<Value> {
    let run = context
        .storage
        .create_run("individual lifecycle smoke", &context.repo, None)?;
    let first = context
        .supervisor
        .spawn_agent(lifecycle_spec(
            context,
            run.id,
            "close-me",
            "Do not provide a final answer. Wait for a follow-up message.",
        ))
        .await?;
    let second = context
        .supervisor
        .spawn_agent(lifecycle_spec(
            context,
            run.id,
            "survivor",
            "Reply with exactly OK.",
        ))
        .await?;
    let result: Result<Value> = async {
        let before = wait_for_sessions(&context.storage, &[first.id, second.id], timeout).await?;
        context.supervisor.close(first.id).await?;
        let survivor = context
            .supervisor
            .wait_for_terminal(second.id, timeout)
            .await?;
        let closed = context.storage.get_worker(first.id)?;
        let passed = closed.status == WorkerStatus::Closed && survivor.status == WorkerStatus::Idle;
        Ok(json!({
            "run_id": run.id,
            "passed": passed,
            "before_close": before,
            "closed_worker": closed,
            "surviving_worker": survivor
        }))
    }
    .await;
    let close_result = context.supervisor.close_all().await;
    let summary = result?;
    close_result?;
    Ok(summary)
}

fn lifecycle_spec(context: &Context, run_id: Uuid, name: &str, prompt: &str) -> AgentSpec {
    AgentSpec {
        run_id,
        name: name.into(),
        role: AgentRole::Worker,
        model: context.model.clone(),
        provider: Provider::Mistral,
        base_url: None,
        instructions: "Follow the user's exact instruction and keep the response short.".into(),
        initial_prompt: prompt.into(),
        workspace: context.repo.clone(),
        ownership: vec![],
        allowed_commands: vec![],
        approval_mode: ApprovalMode::Auto,
        read_only: true,
        database_path: context.database.clone(),
        max_command_seconds: 30,
        branch: None,
    }
}

async fn wait_for_sessions(
    storage: &Storage,
    worker_ids: &[Uuid],
    timeout: Duration,
) -> Result<Vec<hive_core::Worker>> {
    let started = tokio::time::Instant::now();
    loop {
        let workers = worker_ids
            .iter()
            .map(|id| storage.get_worker(*id))
            .collect::<Result<Vec<_>>>()?;
        if workers.iter().all(|worker| worker.session_id.is_some()) {
            return Ok(workers);
        }
        if let Some(worker) = workers
            .iter()
            .find(|worker| worker.status == WorkerStatus::Failed)
        {
            return Err(HiveError::Sidecar(format!(
                "worker {} failed before lifecycle close",
                worker.name
            )));
        }
        if started.elapsed() >= timeout {
            return Err(HiveError::WaitTimeout("session startup".into()));
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn latest_state(storage: &Storage, worker_id: Uuid) -> Result<Value> {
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

fn state_output(state: &Value) -> Result<Value> {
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

fn read_plan(path: &Path) -> Result<Plan> {
    let path = absolute(path)?;
    let plan: Plan = serde_json::from_slice(&std::fs::read(path)?)?;
    normalize_plan(&plan)
}

fn default_sidecar_directory() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("HIVE_SIDECAR_DIR") {
        return Ok(std::fs::canonicalize(path)?);
    }
    let current = std::env::current_dir()?.join("sidecar");
    if current.is_dir() {
        return Ok(std::fs::canonicalize(current)?);
    }
    Ok(std::fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar"),
    )?)
}

fn absolute(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.into())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

fn print(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
