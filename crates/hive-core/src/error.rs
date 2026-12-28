use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum HiveError {
    #[error("invalid plan: {0}")]
    InvalidPlan(String),
    #[error("invalid worker specification: {0}")]
    InvalidSpec(String),
    #[error("worker not found: {0}")]
    WorkerNotFound(String),
    #[error("run not found: {0}")]
    RunNotFound(String),
    #[error("worker {0} is already closed")]
    WorkerClosed(String),
    #[error("command failed: {program} {args}: {message}")]
    CommandFailed {
        program: String,
        args: String,
        message: String,
    },
    #[error("command timed out after {0} seconds: {1}")]
    CommandTimeout(u64, String),
    #[error("path outside assigned workspace: {0}")]
    PathOutsideWorkspace(PathBuf),
    #[error("path outside worker ownership: {0}")]
    PathOutsideOwnership(PathBuf),
    #[error("git operation failed: {0}")]
    Git(String),
    #[error("merge conflict while integrating {0}; worker worktrees were preserved")]
    MergeConflict(String),
    #[error("sidecar error: {0}")]
    Sidecar(String),
    #[error("timed out waiting for worker {0}")]
    WaitTimeout(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, HiveError>;
