use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

use crate::error::{HiveError, Result};
use crate::model::{
    AgentRole, AgentSpec, BoardPost, EventRecord, Plan, Run, VerificationRecord, Worker,
    WorkerStatus,
};

#[derive(Clone)]
pub struct Storage {
    connection: Arc<Mutex<Connection>>,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self> {
        if path != Path::new(":memory:")
            && let Some(parent) = path.parent()
        {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path).map_err(storage_error)?;
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 PRAGMA journal_mode = WAL;
                 CREATE TABLE IF NOT EXISTS runs (
                     id TEXT PRIMARY KEY,
                     task TEXT NOT NULL,
                     repository TEXT NOT NULL,
                     status TEXT NOT NULL,
                     plan_json TEXT,
                     integration_workspace TEXT,
                     created_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS workers (
                     id TEXT PRIMARY KEY,
                     run_id TEXT NOT NULL REFERENCES runs(id),
                     name TEXT NOT NULL,
                     role TEXT NOT NULL,
                     status TEXT NOT NULL,
                     session_id TEXT,
                     workspace TEXT NOT NULL,
                     branch TEXT,
                     spec_json TEXT NOT NULL,
                     created_at INTEGER NOT NULL,
                     updated_at INTEGER NOT NULL,
                     UNIQUE(run_id, name)
                 );
                 CREATE TABLE IF NOT EXISTS events (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     run_id TEXT NOT NULL REFERENCES runs(id),
                     worker_id TEXT NOT NULL REFERENCES workers(id),
                     kind TEXT NOT NULL,
                     payload TEXT NOT NULL,
                     created_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS board_posts (
                     id TEXT PRIMARY KEY,
                     run_id TEXT NOT NULL REFERENCES runs(id),
                     author_id TEXT NOT NULL REFERENCES workers(id),
                     author TEXT NOT NULL,
                     content TEXT NOT NULL,
                     mentions TEXT NOT NULL,
                     created_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS verifications (
                     id TEXT PRIMARY KEY,
                     run_id TEXT NOT NULL REFERENCES runs(id),
                     results_json TEXT NOT NULL,
                     passed INTEGER NOT NULL,
                     created_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS app_settings (
                     key TEXT PRIMARY KEY,
                     value TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS events_worker_id_id ON events(worker_id, id);
                 CREATE INDEX IF NOT EXISTS board_posts_run_id_id ON board_posts(run_id, created_at);
                 CREATE INDEX IF NOT EXISTS verifications_run_id_id ON verifications(run_id, created_at);",
            )
            .map_err(storage_error)?;
        match connection.execute("ALTER TABLE runs ADD COLUMN base_commit TEXT", []) {
            Ok(_) => {}
            Err(error) if error.to_string().contains("duplicate column name") => {}
            Err(error) => return Err(storage_error(error)),
        }
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    pub fn in_memory() -> Result<Self> {
        Self::open(Path::new(":memory:"))
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.lock()?
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.lock()?
            .execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| HiveError::Storage("storage connection lock was poisoned".into()))
    }

    pub fn create_run(&self, task: &str, repository: &Path, plan: Option<&Plan>) -> Result<Run> {
        let run = Run {
            id: Uuid::new_v4(),
            task: task.into(),
            repository: repository.into(),
            status: "planning".into(),
            plan_json: plan.map(serde_json::to_string).transpose()?,
            integration_workspace: None,
            created_at: Utc::now(),
            base_commit: repository_head(repository),
        };
        self.lock()?
            .execute(
                "INSERT INTO runs (id, task, repository, status, plan_json, created_at, base_commit)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    run.id.to_string(),
                    run.task,
                    path_string(&run.repository),
                    run.status,
                    run.plan_json,
                    run.created_at.timestamp_millis(),
                    run.base_commit
                ],
            )
            .map_err(storage_error)?;
        Ok(run)
    }

    pub fn get_run(&self, id: Uuid) -> Result<Run> {
        self.lock()?
            .query_row(
                "SELECT * FROM runs WHERE id = ?1",
                [id.to_string()],
                map_run,
            )
            .optional()
            .map_err(storage_error)?
            .ok_or(HiveError::RunNotFound(id.to_string()))
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<Run>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT * FROM runs ORDER BY created_at DESC LIMIT ?1")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([limit as i64], map_run)
            .map_err(storage_error)?;
        collect_rows(rows)
    }

    pub fn update_run_status(&self, id: Uuid, status: &str) -> Result<()> {
        self.lock()?
            .execute(
                "UPDATE runs SET status = ?2 WHERE id = ?1",
                params![id.to_string(), status],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn set_run_plan(&self, id: Uuid, plan: &Plan) -> Result<()> {
        self.lock()?
            .execute(
                "UPDATE runs SET plan_json = ?2 WHERE id = ?1",
                params![id.to_string(), serde_json::to_string(plan)?],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn set_integration_workspace(&self, id: Uuid, workspace: &Path) -> Result<()> {
        self.lock()?
            .execute(
                "UPDATE runs SET integration_workspace = ?2, status = 'integrated' WHERE id = ?1",
                params![id.to_string(), path_string(workspace)],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn insert_worker(&self, id: Uuid, spec: &AgentSpec) -> Result<Worker> {
        let now = Utc::now();
        let worker = Worker {
            id,
            run_id: spec.run_id,
            name: spec.name.clone(),
            role: spec.role,
            status: WorkerStatus::Spawning,
            session_id: None,
            workspace: spec.workspace.clone(),
            branch: spec.branch.clone(),
            spec_json: serde_json::to_string(spec)?,
            created_at: now,
            updated_at: now,
        };
        self.lock()?
            .execute(
                "INSERT INTO workers (
                     id, run_id, name, role, status, workspace, branch, spec_json, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    worker.id.to_string(),
                    worker.run_id.to_string(),
                    worker.name,
                    role_name(worker.role),
                    status_name(worker.status),
                    path_string(&worker.workspace),
                    worker.branch,
                    worker.spec_json,
                    worker.created_at.timestamp_millis(),
                    worker.updated_at.timestamp_millis()
                ],
            )
            .map_err(storage_error)?;
        Ok(worker)
    }

    pub fn get_worker(&self, id: Uuid) -> Result<Worker> {
        self.lock()?
            .query_row(
                "SELECT * FROM workers WHERE id = ?1",
                [id.to_string()],
                map_worker,
            )
            .optional()
            .map_err(storage_error)?
            .ok_or(HiveError::WorkerNotFound(id.to_string()))
    }

    pub fn get_worker_by_name(&self, run_id: Uuid, name: &str) -> Result<Worker> {
        self.lock()?
            .query_row(
                "SELECT * FROM workers WHERE run_id = ?1 AND name = ?2",
                params![run_id.to_string(), name],
                map_worker,
            )
            .optional()
            .map_err(storage_error)?
            .ok_or_else(|| HiveError::WorkerNotFound(name.into()))
    }

    pub fn list_workers(&self, run_id: Uuid) -> Result<Vec<Worker>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT * FROM workers WHERE run_id = ?1 ORDER BY created_at, name")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([run_id.to_string()], map_worker)
            .map_err(storage_error)?;
        collect_rows(rows)
    }

    pub fn update_worker_status(&self, id: Uuid, status: WorkerStatus) -> Result<()> {
        self.lock()?
            .execute(
                "UPDATE workers SET status = ?2, updated_at = ?3 WHERE id = ?1",
                params![
                    id.to_string(),
                    status_name(status),
                    Utc::now().timestamp_millis()
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn set_session_id(&self, id: Uuid, session_id: &str) -> Result<()> {
        self.lock()?
            .execute(
                "UPDATE workers SET session_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![id.to_string(), session_id, Utc::now().timestamp_millis()],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn record_event(
        &self,
        run_id: Uuid,
        worker_id: Uuid,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<EventRecord> {
        let now = Utc::now();
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO events (run_id, worker_id, kind, payload, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    run_id.to_string(),
                    worker_id.to_string(),
                    kind,
                    serde_json::to_string(&payload)?,
                    now.timestamp_millis()
                ],
            )
            .map_err(storage_error)?;
        Ok(EventRecord {
            id: connection.last_insert_rowid(),
            run_id,
            worker_id,
            kind: kind.into(),
            payload,
            created_at: now,
        })
    }

    pub fn list_events(&self, worker_id: Uuid, limit: usize) -> Result<Vec<EventRecord>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT * FROM events WHERE worker_id = ?1 ORDER BY id DESC LIMIT ?2")
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![worker_id.to_string(), limit as i64], map_event)
            .map_err(storage_error)?;
        let mut events = collect_rows(rows)?;
        events.reverse();
        Ok(events)
    }

    pub fn add_board_post(
        &self,
        run_id: Uuid,
        author_id: Uuid,
        author: &str,
        content: &str,
        mentions: &[String],
    ) -> Result<BoardPost> {
        let post = BoardPost {
            id: Uuid::new_v4(),
            run_id,
            author_id,
            author: author.into(),
            content: content.into(),
            mentions: mentions.into(),
            created_at: Utc::now(),
        };
        self.lock()?
            .execute(
                "INSERT INTO board_posts (id, run_id, author_id, author, content, mentions, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    post.id.to_string(),
                    post.run_id.to_string(),
                    post.author_id.to_string(),
                    post.author,
                    post.content,
                    serde_json::to_string(&post.mentions)?,
                    post.created_at.timestamp_millis()
                ],
            )
            .map_err(storage_error)?;
        Ok(post)
    }

    pub fn record_verification(
        &self,
        run_id: Uuid,
        results: &[crate::model::VerificationResult],
    ) -> Result<VerificationRecord> {
        let record = VerificationRecord {
            id: Uuid::new_v4(),
            run_id,
            results: results.into(),
            passed: results.iter().all(|result| result.passed()),
            created_at: Utc::now(),
        };
        self.lock()?
            .execute(
                "INSERT INTO verifications (id, run_id, results_json, passed, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    record.id.to_string(),
                    record.run_id.to_string(),
                    serde_json::to_string(&record.results)?,
                    record.passed,
                    record.created_at.timestamp_millis()
                ],
            )
            .map_err(storage_error)?;
        Ok(record)
    }

    pub fn list_verifications(
        &self,
        run_id: Uuid,
        limit: usize,
    ) -> Result<Vec<VerificationRecord>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT * FROM verifications WHERE run_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT ?2",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![run_id.to_string(), limit as i64], map_verification)
            .map_err(storage_error)?;
        let mut records = collect_rows(rows)?;
        records.reverse();
        Ok(records)
    }

    pub fn list_board_posts(&self, run_id: Uuid, limit: usize) -> Result<Vec<BoardPost>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT * FROM board_posts WHERE run_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT ?2",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![run_id.to_string(), limit as i64], map_board_post)
            .map_err(storage_error)?;
        let mut posts = collect_rows(rows)?;
        posts.reverse();
        Ok(posts)
    }
}

fn collect_rows<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&Row<'_>) -> rusqlite::Result<T>>,
) -> Result<Vec<T>> {
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(storage_error)
}

fn map_run(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: parse_uuid(row.get::<_, String>(0)?),
        task: row.get(1)?,
        repository: PathBuf::from(row.get::<_, String>(2)?),
        status: row.get(3)?,
        plan_json: row.get(4)?,
        integration_workspace: row.get::<_, Option<String>>(5)?.map(PathBuf::from),
        created_at: parse_time(row.get(6)?),
        base_commit: row.get(7)?,
    })
}

fn map_worker(row: &Row<'_>) -> rusqlite::Result<Worker> {
    Ok(Worker {
        id: parse_uuid(row.get::<_, String>(0)?),
        run_id: parse_uuid(row.get::<_, String>(1)?),
        name: row.get(2)?,
        role: parse_role(&row.get::<_, String>(3)?),
        status: parse_status(&row.get::<_, String>(4)?),
        session_id: row.get(5)?,
        workspace: PathBuf::from(row.get::<_, String>(6)?),
        branch: row.get(7)?,
        spec_json: row.get(8)?,
        created_at: parse_time(row.get(9)?),
        updated_at: parse_time(row.get(10)?),
    })
}

fn map_event(row: &Row<'_>) -> rusqlite::Result<EventRecord> {
    let payload = row.get::<_, String>(4)?;
    Ok(EventRecord {
        id: row.get(0)?,
        run_id: parse_uuid(row.get::<_, String>(1)?),
        worker_id: parse_uuid(row.get::<_, String>(2)?),
        kind: row.get(3)?,
        payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::String(payload)),
        created_at: parse_time(row.get(5)?),
    })
}

fn map_verification(row: &Row<'_>) -> rusqlite::Result<VerificationRecord> {
    let results = row.get::<_, String>(2)?;
    Ok(VerificationRecord {
        id: parse_uuid(row.get::<_, String>(0)?),
        run_id: parse_uuid(row.get::<_, String>(1)?),
        results: serde_json::from_str(&results).unwrap_or_default(),
        passed: row.get::<_, bool>(3)?,
        created_at: parse_time(row.get(4)?),
    })
}

fn map_board_post(row: &Row<'_>) -> rusqlite::Result<BoardPost> {
    let mentions = row.get::<_, String>(5)?;
    Ok(BoardPost {
        id: parse_uuid(row.get::<_, String>(0)?),
        run_id: parse_uuid(row.get::<_, String>(1)?),
        author_id: parse_uuid(row.get::<_, String>(2)?),
        author: row.get(3)?,
        content: row.get(4)?,
        mentions: serde_json::from_str(&mentions).unwrap_or_default(),
        created_at: parse_time(row.get(6)?),
    })
}

fn repository_head(repository: &Path) -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn parse_uuid(value: String) -> Uuid {
    Uuid::parse_str(&value).unwrap_or(Uuid::nil())
}

fn parse_time(value: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(value).unwrap_or(DateTime::UNIX_EPOCH)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn role_name(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Coordinator => "coordinator",
        AgentRole::Worker => "worker",
        AgentRole::Verifier => "verifier",
    }
}

fn parse_role(value: &str) -> AgentRole {
    match value {
        "coordinator" => AgentRole::Coordinator,
        "verifier" => AgentRole::Verifier,
        _ => AgentRole::Worker,
    }
}

fn status_name(status: WorkerStatus) -> &'static str {
    match status {
        WorkerStatus::Spawning => "spawning",
        WorkerStatus::Running => "running",
        WorkerStatus::Waiting => "waiting",
        WorkerStatus::Idle => "idle",
        WorkerStatus::Closing => "closing",
        WorkerStatus::Closed => "closed",
        WorkerStatus::Failed => "failed",
    }
}

fn parse_status(value: &str) -> WorkerStatus {
    match value {
        "spawning" => WorkerStatus::Spawning,
        "running" => WorkerStatus::Running,
        "waiting" => WorkerStatus::Waiting,
        "idle" => WorkerStatus::Idle,
        "closing" => WorkerStatus::Closing,
        "closed" => WorkerStatus::Closed,
        _ => WorkerStatus::Failed,
    }
}

fn storage_error(error: rusqlite::Error) -> HiveError {
    HiveError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ApprovalMode, CommandSpec, Provider};

    fn spec(run_id: Uuid, name: &str, database_path: &Path) -> AgentSpec {
        AgentSpec {
            run_id,
            name: name.into(),
            role: AgentRole::Worker,
            model: "mistral-large-latest".into(),
            provider: Provider::Mistral,
            base_url: None,
            instructions: "Work only on the assignment".into(),
            initial_prompt: "Implement the assignment".into(),
            workspace: PathBuf::from("/tmp/workspace"),
            ownership: vec!["src".into()],
            allowed_commands: vec![CommandSpec::new("cargo", vec!["test".into()])],
            approval_mode: ApprovalMode::Auto,
            read_only: false,
            database_path: database_path.into(),
            max_command_seconds: 30,
            branch: None,
        }
    }

    #[test]
    fn persists_runs_workers_events_and_board_posts() {
        let storage = Storage::in_memory().unwrap();
        let run = storage
            .create_run("task", Path::new("/tmp/repo"), None)
            .unwrap();
        let worker = storage
            .insert_worker(
                Uuid::new_v4(),
                &spec(run.id, "worker-one", Path::new(":memory:")),
            )
            .unwrap();
        storage
            .update_worker_status(worker.id, WorkerStatus::Running)
            .unwrap();
        storage.set_session_id(worker.id, "session-one").unwrap();
        storage
            .record_event(run.id, worker.id, "test", serde_json::json!({"ok": true}))
            .unwrap();
        storage
            .add_board_post(run.id, worker.id, "worker-one", "hello", &["all".into()])
            .unwrap();

        assert_eq!(
            storage.get_worker(worker.id).unwrap().status,
            WorkerStatus::Running
        );
        assert_eq!(
            storage.get_worker(worker.id).unwrap().session_id.as_deref(),
            Some("session-one")
        );
        assert_eq!(storage.list_events(worker.id, 10).unwrap().len(), 1);
        assert_eq!(storage.list_board_posts(run.id, 10).unwrap().len(), 1);
    }
}
