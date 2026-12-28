use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use hive_core::operations::{
    CoordinateOptions, DiffReview, RunDetail, coordinate, diff_review, integrate_and_verify,
    run_detail as load_run_detail, run_root, verify_run as verify_run_operation,
};
use hive_core::plan::normalize_plan;
use hive_core::{
    ApprovalMode, EventRecord, Plan, Provider, Run, RuntimeOptions, SidecarConfig, Storage,
    Supervisor, VerificationRecord,
};
use serde::Serialize;

mod settings;
use serde_json::json;
use settings::{Settings, SettingsStore, SettingsView};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

struct AppState {
    storage: Storage,
    database: PathBuf,
    sidecar: SidecarConfig,
    settings: SettingsStore,
    supervisors: Mutex<HashMap<Uuid, Supervisor>>,
}

#[derive(Serialize)]
struct PlanView {
    run_id: Uuid,
    plan: Plan,
}

fn sidecar_near_executable(executable: &Path) -> Option<PathBuf> {
    let bin = executable.parent()?;
    let prefix = bin.parent()?;
    let candidates = [
        bin.join("sidecar"),
        prefix.join("sidecar"),
        prefix.join("share/hive-swarm/sidecar"),
    ];
    candidates
        .iter()
        .find(|candidate| candidate.is_dir())
        .and_then(|candidate| candidate.canonicalize().ok())
}

fn sidecar_directory() -> std::io::Result<PathBuf> {
    if let Some(directory) = std::env::var_os("HIVE_SIDECAR_DIR") {
        return std::fs::canonicalize(directory);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = sidecar_near_executable(&executable)
    {
        return Ok(directory);
    }
    std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar"))
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let database = app.path().app_data_dir()?.join("hive.db");
            let storage = Storage::open(&database)?;
            let sidecar = SidecarConfig::installed(&sidecar_directory()?);
            let settings = SettingsStore::new(storage.clone());
            app.manage(AppState {
                storage,
                database,
                sidecar,
                settings,
                supervisors: Mutex::new(HashMap::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_runs,
            get_run_detail,
            get_settings,
            save_settings,
            save_token,
            clear_token,
            plan_swarm,
            start_swarm,
            message_worker,
            interrupt_worker,
            close_worker,
            close_run,
            answer_worker,
            integrate_verify,
            verify_run,
            get_worker_events,
            get_diff_review,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Cattle Swarm");
}

#[tauri::command]
async fn list_runs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<Run>, String> {
    state
        .storage
        .list_runs(limit.unwrap_or(50))
        .map_err(display)
}

#[tauri::command]
async fn get_run_detail(state: State<'_, AppState>, run_id: Uuid) -> Result<RunDetail, String> {
    load_run_detail(&state.storage, run_id).map_err(display)
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<SettingsView, String> {
    let store = state.settings.clone();
    run_blocking(move || store.view()).await
}

#[tauri::command]
async fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<SettingsView, String> {
    let store = state.settings.clone();
    run_blocking(move || {
        store.save(settings)?;
        store.view()
    })
    .await
}

#[tauri::command]
async fn save_token(
    state: State<'_, AppState>,
    provider: Provider,
    token: String,
    session_only: bool,
) -> Result<SettingsView, String> {
    let store = state.settings.clone();
    run_blocking(move || store.save_token(provider, token, session_only)).await
}

#[tauri::command]
async fn clear_token(
    state: State<'_, AppState>,
    provider: Provider,
) -> Result<SettingsView, String> {
    let store = state.settings.clone();
    run_blocking(move || store.clear_token(provider)).await
}

#[tauri::command]
async fn plan_swarm(
    app: AppHandle,
    state: State<'_, AppState>,
    repo: String,
    task: String,
) -> Result<PlanView, String> {
    let repo = std::fs::canonicalize(repo).map_err(display)?;
    let store = state.settings.clone();
    let (settings, runtime) = run_blocking(move || store.runtime()).await?;
    let model = runtime.model().to_string();
    let mut settings = settings;
    settings.repository = repo.to_string_lossy().into_owned();
    let settings = state.settings.save(settings)?;
    let run = state
        .storage
        .create_run(&task, &repo, None)
        .map_err(display)?;
    let supervisor = register_supervisor(&app, &state, run.id, runtime)?;
    let plan = coordinate(
        &supervisor,
        &state.storage,
        &run,
        CoordinateOptions {
            database: state.database.clone(),
            model,
            task,
            timeout: Duration::from_secs(settings.plan_timeout),
            close_after: false,
        },
    )
    .await
    .map_err(display)?;
    Ok(PlanView {
        run_id: run.id,
        plan,
    })
}

#[tauri::command]
async fn start_swarm(
    state: State<'_, AppState>,
    run_id: Uuid,
    plan: Plan,
    approval_mode: ApprovalMode,
) -> Result<RunDetail, String> {
    let plan = normalize_plan(&plan).map_err(display)?;
    let run = state.storage.get_run(run_id).map_err(display)?;
    state.storage.set_run_plan(run_id, &plan).map_err(display)?;
    let supervisor = get_supervisor(&state, run_id)?;
    let model = supervisor.model().to_string();
    supervisor
        .spawn_plan_workers(
            &run,
            &plan,
            &run_root(run_id).join("workers"),
            &model,
            approval_mode,
        )
        .await
        .map_err(display)?;
    load_run_detail(&state.storage, run_id).map_err(display)
}

#[tauri::command]
async fn message_worker(
    state: State<'_, AppState>,
    run_id: Uuid,
    worker_id: Uuid,
    content: String,
) -> Result<(), String> {
    get_supervisor(&state, run_id)?
        .message(worker_id, &content)
        .await
        .map_err(display)
}

#[tauri::command]
async fn interrupt_worker(
    state: State<'_, AppState>,
    run_id: Uuid,
    worker_id: Uuid,
) -> Result<(), String> {
    get_supervisor(&state, run_id)?
        .interrupt(worker_id)
        .await
        .map_err(display)
}

#[tauri::command]
async fn close_worker(
    state: State<'_, AppState>,
    run_id: Uuid,
    worker_id: Uuid,
) -> Result<(), String> {
    get_supervisor(&state, run_id)?
        .close(worker_id)
        .await
        .map_err(display)
}

#[tauri::command]
async fn close_run(state: State<'_, AppState>, run_id: Uuid) -> Result<(), String> {
    get_supervisor(&state, run_id)?
        .close_all()
        .await
        .map_err(display)
}

#[tauri::command]
async fn answer_worker(
    state: State<'_, AppState>,
    run_id: Uuid,
    worker_id: Uuid,
    turn_id: String,
    callback_id: String,
    allow: bool,
    reason: Option<String>,
) -> Result<(), String> {
    get_supervisor(&state, run_id)?
        .answer(worker_id, &turn_id, &callback_id, allow, reason.as_deref())
        .await
        .map_err(display)
}

#[tauri::command]
async fn integrate_verify(
    state: State<'_, AppState>,
    run_id: Uuid,
) -> Result<serde_json::Value, String> {
    let supervisor = get_supervisor(&state, run_id)?;
    let model = supervisor.model().to_string();
    let settings = state.settings.load()?;
    integrate_and_verify(
        &supervisor,
        &state.storage,
        run_id,
        &model,
        Duration::from_secs(settings.verification_timeout),
    )
    .await
    .map_err(display)
}

#[tauri::command]
async fn verify_run(
    state: State<'_, AppState>,
    run_id: Uuid,
) -> Result<VerificationRecord, String> {
    let settings = state.settings.load()?;
    verify_run_operation(
        &state.storage,
        run_id,
        Duration::from_secs(settings.verification_timeout),
    )
    .await
    .map_err(display)
}

#[tauri::command]
async fn get_worker_events(
    state: State<'_, AppState>,
    worker_id: Uuid,
    limit: Option<usize>,
) -> Result<Vec<EventRecord>, String> {
    state
        .storage
        .list_events(worker_id, limit.unwrap_or(200))
        .map_err(display)
}

#[tauri::command]
async fn get_diff_review(state: State<'_, AppState>, run_id: Uuid) -> Result<DiffReview, String> {
    diff_review(&state.storage, run_id).await.map_err(display)
}

fn register_supervisor(
    app: &AppHandle,
    state: &AppState,
    run_id: Uuid,
    runtime: RuntimeOptions,
) -> Result<Supervisor, String> {
    let supervisor = Supervisor::with_runtime(
        state.storage.clone(),
        state.database.clone(),
        state.sidecar.clone(),
        runtime,
    );
    state
        .supervisors
        .lock()
        .map_err(|_| "supervisor lock was poisoned".to_string())?
        .insert(run_id, supervisor.clone());
    let mut events = supervisor.subscribe();
    let handle = app.clone();
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    let _ = handle.emit(
                        "hive://event",
                        json!({
                            "run_id": run_id,
                            "worker_id": event.worker_id,
                            "kind": event.kind,
                            "payload": event.payload
                        }),
                    );
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    Ok(supervisor)
}

fn get_supervisor(state: &AppState, run_id: Uuid) -> Result<Supervisor, String> {
    state
        .supervisors
        .lock()
        .map_err(|_| "supervisor lock was poisoned".to_string())?
        .get(&run_id)
        .cloned()
        .ok_or_else(|| {
            "this run has no active local runtime; its saved history is still available".into()
        })
}

async fn run_blocking<T>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String>
where
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(display)?
}

fn display(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::sidecar_near_executable;

    #[test]
    fn finds_sidecar_in_installed_prefix() {
        let root = std::env::temp_dir().join(format!("hive-desktop-{}", uuid::Uuid::new_v4()));
        let bin = root.join("bin");
        let sidecar = root.join("sidecar");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&sidecar).unwrap();
        let executable = bin.join("hive-swarm");
        std::fs::write(&executable, "").unwrap();

        assert_eq!(
            sidecar_near_executable(&executable),
            Some(sidecar.canonicalize().unwrap())
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
