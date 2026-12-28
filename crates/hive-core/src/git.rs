use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::Command;

use crate::error::{HiveError, Result};
use crate::model::{CommandSpec, VerificationResult};
use crate::plan::{normalize_relative, validate_command};

#[derive(Debug, Clone)]
pub struct WorkerChanges {
    pub name: String,
    pub workspace: PathBuf,
    pub branch: String,
    pub ownership: Vec<String>,
}

pub async fn create_worktree(repository: &Path, branch: &str, workspace: &Path) -> Result<()> {
    validate_branch(branch)?;
    if workspace.exists() {
        return Err(HiveError::Git(format!(
            "worktree path already exists: {}",
            workspace.display()
        )));
    }
    if let Some(parent) = workspace.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .arg("worktree")
        .arg("add")
        .arg("-b")
        .arg(branch)
        .arg(workspace)
        .arg("HEAD")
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
    Ok(())
}

pub async fn commit_worker(changes: &WorkerChanges) -> Result<bool> {
    for owned in &changes.ownership {
        normalize_relative(owned)?;
    }
    let status = git_output(
        &changes.workspace,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )
    .await?;
    let status_text = String::from_utf8_lossy(&status.stdout);
    let changed: Vec<&str> = status_text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            if line.contains(" -> ") {
                return Err(HiveError::Git(format!(
                    "renames require manual integration: {line}"
                )));
            }
            line.get(3..)
                .ok_or_else(|| HiveError::Git(format!("could not parse git status line: {line}")))
        })
        .collect::<Result<_>>()?;
    let changed: Vec<&str> = changed
        .into_iter()
        .filter(|path| !is_generated_artifact(path))
        .collect();

    for path in &changed {
        let normalized = normalize_relative(path)?;
        let allowed = changes.ownership.iter().any(|owned| {
            normalize_relative(owned)
                .map(|owner| normalized.starts_with(owner))
                .unwrap_or(false)
        });
        if !allowed {
            return Err(HiveError::PathOutsideOwnership(PathBuf::from(path)));
        }
    }
    if changed.is_empty() {
        return Ok(false);
    }

    let mut add = Command::new("git");
    add.arg("-C").arg(&changes.workspace).arg("add").arg("--");
    for owned in &changes.ownership {
        add.arg(owned);
    }
    let output = add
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

    let message = format!("hive: {}", changes.name);
    let output = Command::new("git")
        .arg("-C")
        .arg(&changes.workspace)
        .arg("-c")
        .arg("user.name=Cattle Swarm")
        .arg("-c")
        .arg("user.email=hive@localhost")
        .arg("commit")
        .arg("-m")
        .arg(message)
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
    Ok(true)
}

pub async fn integrate_workers(
    repository: &Path,
    integration_workspace: &Path,
    integration_branch: &str,
    workers: &[WorkerChanges],
) -> Result<()> {
    create_worktree(repository, integration_branch, integration_workspace).await?;
    for worker in workers {
        commit_worker(worker).await?;
        let output = Command::new("git")
            .arg("-C")
            .arg(integration_workspace)
            .arg("merge")
            .arg("--no-ff")
            .arg(&worker.branch)
            .arg("-m")
            .arg(format!("hive: integrate {}", worker.name))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .output()
            .await?;
        if !output.status.success() {
            let _ = Command::new("git")
                .arg("-C")
                .arg(integration_workspace)
                .arg("merge")
                .arg("--abort")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
            return Err(HiveError::MergeConflict(worker.name.clone()));
        }
    }
    Ok(())
}

pub async fn verify_commands(
    workspace: &Path,
    commands: &[CommandSpec],
    timeout: Duration,
) -> Result<Vec<VerificationResult>> {
    let mut results = Vec::with_capacity(commands.len());
    for command in commands {
        validate_command(command)?;
        let started = Instant::now();
        let mut args: Vec<OsString> = command.args.iter().map(OsString::from).collect();
        let result = run_process(OsStr::new(&command.program), &mut args, workspace, timeout).await;
        match result {
            Ok(output) => results.push(VerificationResult {
                command: command.clone(),
                exit_code: output.status.code().unwrap_or(1),
                stdout: truncate(&String::from_utf8_lossy(&output.stdout)),
                stderr: truncate(&String::from_utf8_lossy(&output.stderr)),
                duration_ms: started.elapsed().as_millis(),
            }),
            Err(HiveError::CommandTimeout(seconds, message)) => {
                results.push(VerificationResult {
                    command: command.clone(),
                    exit_code: 124,
                    stdout: String::new(),
                    stderr: format!("timed out after {seconds} seconds: {message}"),
                    duration_ms: started.elapsed().as_millis(),
                });
            }
            Err(error) => return Err(error),
        }
    }
    Ok(results)
}

async fn git_output(workspace: &Path, args: &[&str]) -> Result<std::process::Output> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(workspace)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = command.output().await?;
    if !output.status.success() {
        return Err(HiveError::Git(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(output)
}

async fn run_process(
    program: &OsStr,
    args: &mut [OsString],
    workspace: &Path,
    timeout: Duration,
) -> Result<std::process::Output> {
    let display = std::iter::once(program.to_string_lossy())
        .chain(args.iter().map(|arg| arg.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(workspace)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", workspace)
        .env("LANG", "C.UTF-8")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    for name in ["RUSTUP_TOOLCHAIN", "TMPDIR"] {
        if let Ok(value) = std::env::var(name) {
            command.env(name, value);
        }
    }
    let source_home = std::env::var("HOME").ok();
    for (name, directory) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        let value = std::env::var(name).ok().or_else(|| {
            source_home.as_ref().and_then(|home| {
                let candidate = Path::new(home).join(directory);
                candidate
                    .is_dir()
                    .then(|| candidate.to_string_lossy().into_owned())
            })
        });
        if let Some(value) = value {
            command.env(name, value);
        }
    }
    let child = command.spawn().map_err(|error| HiveError::CommandFailed {
        program: program.to_string_lossy().into_owned(),
        args: display.clone(),
        message: error.to_string(),
    })?;
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(output) => output.map_err(HiveError::Io),
        Err(_) => Err(HiveError::CommandTimeout(timeout.as_secs(), display)),
    }
}

fn is_generated_artifact(path: &str) -> bool {
    normalize_relative(path)
        .map(|path| path.starts_with("target"))
        .unwrap_or(false)
}

fn validate_branch(branch: &str) -> Result<()> {
    if !branch.starts_with("hive/")
        || branch.contains("..")
        || branch.contains(' ')
        || branch.contains('~')
        || branch.contains('^')
        || branch.contains(':')
        || branch.contains('\\')
        || branch.ends_with('/')
        || branch.ends_with(".lock")
    {
        return Err(HiveError::Git(format!("invalid branch name: {branch}")));
    }
    Ok(())
}

fn truncate(value: &str) -> String {
    const LIMIT: usize = 32_768;
    if value.len() <= LIMIT {
        return value.into();
    }
    let mut boundary = LIMIT;
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    format!("{}\n[output truncated]", &value[..boundary])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command as StdCommand;

    fn git(repo: &Path, args: &[&str]) {
        let status = StdCommand::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn repository() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@localhost"]);
        std::fs::create_dir(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn value() -> u8 { 1 }\n").unwrap();
        std::fs::write(repo.join("README.md"), "fixture\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "baseline"]);
        (temp, repo)
    }

    #[tokio::test]
    async fn creates_isolated_worktrees() {
        let (_temp, repo) = repository();
        let workspace = repo.parent().unwrap().join("worker");
        create_worktree(&repo, "hive/test/worker", &workspace)
            .await
            .unwrap();
        std::fs::write(workspace.join("src/lib.rs"), "pub fn value() -> u8 { 2 }\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.join("src/lib.rs")).unwrap(),
            "pub fn value() -> u8 { 1 }\n"
        );
    }

    #[tokio::test]
    async fn rejects_changes_outside_ownership() {
        let (_temp, repo) = repository();
        let workspace = repo.parent().unwrap().join("worker");
        create_worktree(&repo, "hive/test/worker", &workspace)
            .await
            .unwrap();
        std::fs::write(workspace.join("README.md"), "changed\n").unwrap();
        let changes = WorkerChanges {
            name: "worker".into(),
            workspace,
            branch: "hive/test/worker".into(),
            ownership: vec!["src".into()],
        };
        assert!(matches!(
            commit_worker(&changes).await,
            Err(HiveError::PathOutsideOwnership(_))
        ));
    }

    #[tokio::test]
    async fn integrates_disjoint_worker_changes() {
        let (_temp, repo) = repository();
        let first = repo.parent().unwrap().join("first");
        let second = repo.parent().unwrap().join("second");
        create_worktree(&repo, "hive/test/first", &first)
            .await
            .unwrap();
        create_worktree(&repo, "hive/test/second", &second)
            .await
            .unwrap();
        std::fs::write(first.join("src/lib.rs"), "pub fn value() -> u8 { 2 }\n").unwrap();
        std::fs::write(second.join("README.md"), "changed\n").unwrap();
        let workers = vec![
            WorkerChanges {
                name: "first".into(),
                workspace: first,
                branch: "hive/test/first".into(),
                ownership: vec!["src".into()],
            },
            WorkerChanges {
                name: "second".into(),
                workspace: second,
                branch: "hive/test/second".into(),
                ownership: vec!["README.md".into()],
            },
        ];
        let integration = repo.parent().unwrap().join("integration");
        integrate_workers(&repo, &integration, "hive/test/integration", &workers)
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(integration.join("src/lib.rs")).unwrap(),
            "pub fn value() -> u8 { 2 }\n"
        );
        assert_eq!(
            std::fs::read_to_string(integration.join("README.md")).unwrap(),
            "changed\n"
        );
    }

    #[tokio::test]
    async fn ignores_cargo_target_artifacts_during_commit() {
        let (_temp, repo) = repository();
        let workspace = repo.parent().unwrap().join("worker");
        create_worktree(&repo, "hive/test/worker", &workspace)
            .await
            .unwrap();
        std::fs::write(workspace.join("src/lib.rs"), "pub fn value() -> u8 { 2 }\n").unwrap();
        std::fs::create_dir(workspace.join("target")).unwrap();
        std::fs::write(workspace.join("target/artifact"), "generated").unwrap();
        let changes = WorkerChanges {
            name: "worker".into(),
            workspace: workspace.clone(),
            branch: "hive/test/worker".into(),
            ownership: vec!["src".into()],
        };
        assert!(commit_worker(&changes).await.unwrap());
        let status = git_output(
            &workspace,
            &["status", "--porcelain=v1", "--untracked-files=all"],
        )
        .await
        .unwrap();
        let status = String::from_utf8_lossy(&status.stdout);
        assert!(!status.contains("src/lib.rs"));
        assert!(status.contains("target/artifact"));
    }

    #[tokio::test]
    async fn verification_rejects_unsafe_arguments() {
        let (_temp, repo) = repository();
        let output = repo.parent().unwrap().join("outside");
        let result = verify_commands(
            &repo,
            &[CommandSpec::new(
                "git",
                vec!["diff".into(), format!("--output={}", output.display())],
            )],
            Duration::from_secs(10),
        )
        .await;

        assert!(result.is_err());
        assert!(!output.exists());
    }

    #[tokio::test]
    async fn verification_preserves_rustup_defaults() {
        let (_temp, repo) = repository();
        let results = verify_commands(
            &repo,
            &[CommandSpec::new("cargo", vec!["--version".into()])],
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        assert_eq!(results[0].exit_code, 0, "{}", results[0].stderr);
    }

    #[tokio::test]
    async fn verification_captures_failures() {
        let (_temp, repo) = repository();
        let results = verify_commands(
            &repo,
            &[CommandSpec::new(
                "git",
                vec!["status".into(), "--short".into()],
            )],
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        assert!(results[0].passed());
    }
}
