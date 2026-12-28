use std::collections::HashSet;
use std::path::{Component, Path};

use crate::error::{HiveError, Result};
use crate::model::{AgentSpec, CommandSpec, Plan};

pub const MAX_WORKERS: usize = 8;
pub const COMMAND_ALLOWLIST: &str = "Only use these commands: cargo with test, check, clippy, fmt, or build as the first argument; the exact command cargo --version; the exact command cargo metadata --no-deps --format-version 1; and git with status, diff, log, or show as the first argument. Never use any other program, including uuidgen, bash, sh, python, node, npm, ls, or cat. Do not pass Cargo config or runner options, absolute or parent paths, or file-output options. Use direct program and args objects, and use the file tools instead of shell commands for inspection.";

pub fn validate_plan(plan: &Plan) -> Result<()> {
    if plan.task.trim().is_empty() {
        return Err(HiveError::InvalidPlan("task is empty".into()));
    }
    if plan.workers.is_empty() {
        return Err(HiveError::InvalidPlan(
            "at least one worker is required".into(),
        ));
    }
    if plan.workers.len() > MAX_WORKERS {
        return Err(HiveError::InvalidPlan(format!(
            "at most {MAX_WORKERS} workers are allowed"
        )));
    }
    if plan.verification_commands.is_empty() {
        return Err(HiveError::InvalidPlan(
            "at least one verification command is required".into(),
        ));
    }

    let mut names = HashSet::new();
    let mut owners: Vec<(String, std::path::PathBuf)> = Vec::new();
    for worker in &plan.workers {
        validate_name(&worker.name)?;
        if !names.insert(worker.name.as_str()) {
            return Err(HiveError::InvalidPlan(format!(
                "duplicate worker name: {}",
                worker.name
            )));
        }
        if worker.objective.trim().is_empty() || worker.done_criteria.trim().is_empty() {
            return Err(HiveError::InvalidPlan(format!(
                "worker {} needs objective and done criteria",
                worker.name
            )));
        }
        if worker.ownership.is_empty() {
            return Err(HiveError::InvalidPlan(format!(
                "worker {} has no file ownership",
                worker.name
            )));
        }
        for command in &worker.allowed_commands {
            validate_command(command)?;
        }
        for owned in &worker.ownership {
            let path = normalize_relative(owned)?;
            for (other_name, other_path) in &owners {
                if path.starts_with(other_path) || other_path.starts_with(&path) {
                    return Err(HiveError::InvalidPlan(format!(
                        "ownership overlap between {} and {}: {}",
                        other_name, worker.name, owned
                    )));
                }
            }
            owners.push((worker.name.clone(), path));
        }
    }
    for command in &plan.verification_commands {
        validate_command(command)?;
    }
    Ok(())
}

pub fn normalize_plan(plan: &Plan) -> Result<Plan> {
    let mut normalized = plan.clone();
    for worker in &mut normalized.workers {
        for command in &mut worker.allowed_commands {
            *command = normalize_command(command)?;
        }
    }
    for command in &mut normalized.verification_commands {
        *command = normalize_command(command)?;
    }
    validate_plan(&normalized)?;
    Ok(normalized)
}

fn normalize_command(command: &CommandSpec) -> Result<CommandSpec> {
    if !matches!(command.program.as_str(), "bash" | "sh") {
        validate_command(command)?;
        return Ok(command.clone());
    }
    if command.args.len() != 2 || !matches!(command.args[0].as_str(), "-c" | "-lc") {
        return Err(HiveError::InvalidPlan(
            "shell commands must use bash -c or bash -lc with one command string".into(),
        ));
    }
    let words = shell_words::split(&command.args[1])
        .map_err(|error| HiveError::InvalidPlan(format!("invalid shell command: {error}")))?;
    if words
        .iter()
        .any(|word| word.contains([';', '&', '|', '<', '>', '`', '$']))
    {
        return Err(HiveError::InvalidPlan(
            "shell chaining, redirection, and substitution are not allowed".into(),
        ));
    }
    let Some((program, args)) = words.split_first() else {
        return Err(HiveError::InvalidPlan("shell command is empty".into()));
    };
    let direct = CommandSpec::new(program, args.to_vec());
    validate_command(&direct)?;
    Ok(direct)
}

pub fn validate_spec(spec: &AgentSpec) -> Result<()> {
    validate_name(&spec.name)?;
    if spec.instructions.trim().is_empty() || spec.initial_prompt.trim().is_empty() {
        return Err(HiveError::InvalidSpec(
            "instructions and initial prompt are required".into(),
        ));
    }
    if spec.model.trim().is_empty() {
        return Err(HiveError::InvalidSpec("model is required".into()));
    }
    if !spec.workspace.is_absolute() {
        return Err(HiveError::InvalidSpec("workspace must be absolute".into()));
    }
    if !spec.database_path.is_absolute() {
        return Err(HiveError::InvalidSpec(
            "database path must be absolute".into(),
        ));
    }
    if spec.max_command_seconds == 0 || spec.max_command_seconds > 600 {
        return Err(HiveError::InvalidSpec(
            "command timeout must be between 1 and 600 seconds".into(),
        ));
    }
    for owned in &spec.ownership {
        normalize_relative(owned)?;
    }
    for command in &spec.allowed_commands {
        validate_command(command)?;
    }
    Ok(())
}

pub fn normalize_relative(value: &str) -> Result<std::path::PathBuf> {
    let path = Path::new(value);
    if value.trim().is_empty() || path.is_absolute() {
        return Err(HiveError::InvalidPlan(format!(
            "ownership path must be relative: {value}"
        )));
    }
    let mut normalized = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                if part == ".git" || part == ".hive" {
                    return Err(HiveError::InvalidPlan(format!(
                        "ownership path is reserved: {value}"
                    )));
                }
                normalized.push(part);
            }
            Component::CurDir => {}
            _ => {
                return Err(HiveError::InvalidPlan(format!(
                    "ownership path escapes the workspace: {value}"
                )));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(HiveError::InvalidPlan(format!(
            "ownership path is empty: {value}"
        )));
    }
    Ok(normalized)
}

fn validate_name(name: &str) -> Result<()> {
    let valid = name.len() >= 2
        && name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(HiveError::InvalidPlan(format!(
            "invalid worker name: {name}"
        )));
    }
    Ok(())
}

fn unsafe_command_argument(arg: &str) -> bool {
    const UNSAFE_ARGUMENTS: &[&str] = &[
        "--config",
        "-c",
        "--runner",
        "--rustc",
        "--exec",
        "--manifest-path",
        "--target-dir",
        "-C",
        "--directory",
        "--output",
    ];
    UNSAFE_ARGUMENTS.contains(&arg)
        || arg.starts_with("--config=")
        || arg.starts_with("--output=")
        || arg.contains('\0')
        || Path::new(arg).is_absolute()
        || Path::new(arg)
            .components()
            .any(|component| component == Component::ParentDir)
}

pub(crate) fn validate_command(command: &CommandSpec) -> Result<()> {
    if command.program.is_empty()
        || command.program.contains('/')
        || command.program.contains('\\')
        || command.program.contains(';')
        || command.program.contains('&')
        || command.args.iter().any(|arg| unsafe_command_argument(arg))
    {
        return Err(HiveError::InvalidPlan(format!(
            "unsafe command: {}",
            command.display()
        )));
    }
    match command.program.as_str() {
        "cargo" => {
            let is_allowed_query = command.args.as_slice() == ["--version"]
                || command.args.as_slice() == ["metadata", "--no-deps", "--format-version", "1"];
            let allowed = ["test", "check", "clippy", "fmt", "build"];
            if !is_allowed_query
                && command
                    .args
                    .first()
                    .is_none_or(|arg| !allowed.contains(&arg.as_str()))
            {
                return Err(HiveError::InvalidPlan(format!(
                    "cargo subcommand is not allowed: {}",
                    command.display()
                )));
            }
        }
        "git" => {
            let allowed = ["status", "diff", "log", "show"];
            if command
                .args
                .first()
                .is_none_or(|arg| !allowed.contains(&arg.as_str()))
            {
                return Err(HiveError::InvalidPlan(format!(
                    "git subcommand is not allowed: {}",
                    command.display()
                )));
            }
        }
        _ => {
            return Err(HiveError::InvalidPlan(format!(
                "program is not allowlisted: {}",
                command.program
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WorkerPlan;

    fn command() -> CommandSpec {
        CommandSpec::new("cargo", vec!["test".into(), "--workspace".into()])
    }

    fn worker(name: &str, ownership: &str) -> WorkerPlan {
        WorkerPlan {
            name: name.into(),
            role: "implementation".into(),
            objective: "Implement the assigned crate".into(),
            ownership: vec![ownership.into()],
            done_criteria: "Tests pass".into(),
            allowed_commands: vec![command()],
        }
    }

    fn plan() -> Plan {
        Plan {
            task: "Build the fixture".into(),
            workers: vec![
                worker("model", "crates/task-model"),
                worker("store", "crates/task-store"),
            ],
            verification_commands: vec![command()],
        }
    }

    #[test]
    fn accepts_disjoint_workers() {
        assert!(validate_plan(&plan()).is_ok());
    }

    #[test]
    fn accepts_cargo_version() {
        let mut value = plan();
        value.workers[0].allowed_commands =
            vec![CommandSpec::new("cargo", vec!["--version".into()])];
        value.verification_commands = vec![CommandSpec::new(
            "bash",
            vec!["-c".into(), "cargo --version".into()],
        )];

        let normalized = normalize_plan(&value).unwrap();

        assert_eq!(
            normalized.workers[0].allowed_commands[0],
            CommandSpec::new("cargo", vec!["--version".into()])
        );
        assert_eq!(
            normalized.verification_commands[0],
            CommandSpec::new("cargo", vec!["--version".into()])
        );
    }

    #[test]
    fn rejects_cargo_version_with_additional_arguments() {
        let mut value = plan();
        value.verification_commands = vec![CommandSpec::new(
            "cargo",
            vec!["--version".into(), "--verbose".into()],
        )];
        assert!(normalize_plan(&value).is_err());
    }

    #[test]
    fn accepts_cargo_metadata_without_dependencies() {
        let mut value = plan();
        value.workers[0].allowed_commands = vec![CommandSpec::new(
            "cargo",
            vec![
                "metadata".into(),
                "--no-deps".into(),
                "--format-version".into(),
                "1".into(),
            ],
        )];
        value.verification_commands = vec![CommandSpec::new(
            "bash",
            vec![
                "-c".into(),
                "cargo metadata --no-deps --format-version 1".into(),
            ],
        )];

        let normalized = normalize_plan(&value).unwrap();

        assert_eq!(
            normalized.verification_commands[0],
            CommandSpec::new(
                "cargo",
                vec![
                    "metadata".into(),
                    "--no-deps".into(),
                    "--format-version".into(),
                    "1".into(),
                ],
            )
        );
    }

    #[test]
    fn rejects_cargo_metadata_outside_the_allowed_form() {
        for args in [
            vec!["metadata", "--format-version", "1"],
            vec!["metadata", "--no-deps", "--format-version", "2"],
            vec![
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--verbose",
            ],
        ] {
            let mut value = plan();
            value.verification_commands = vec![CommandSpec::new(
                "cargo",
                args.into_iter().map(String::from).collect(),
            )];
            assert!(normalize_plan(&value).is_err());
        }
    }

    #[test]
    fn rejects_overlapping_ownership() {
        let mut value = plan();
        value.workers[1].ownership = vec!["crates".into()];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_parent_and_child_overlap() {
        let mut value = plan();
        value.workers[0].ownership = vec!["crates/task-model/src".into()];
        value.workers[1].ownership = vec!["crates/task-model".into()];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_path_traversal() {
        let mut value = plan();
        value.workers[0].ownership = vec!["../outside".into()];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_absolute_paths() {
        let mut value = plan();
        value.workers[0].ownership = vec!["/tmp/outside".into()];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_duplicate_names() {
        let mut value = plan();
        value.workers[1].name = "model".into();
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_excessive_workers() {
        let mut value = plan();
        value.workers = (0..9)
            .map(|index| worker(&format!("worker-{index}"), &format!("crates/crate-{index}")))
            .collect();
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_missing_done_criteria() {
        let mut value = plan();
        value.workers[0].done_criteria.clear();
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_missing_verification() {
        let mut value = plan();
        value.verification_commands.clear();
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_mutating_git_commands() {
        let mut value = plan();
        value.verification_commands = vec![CommandSpec::new("git", vec!["push".into()])];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_unknown_programs() {
        let mut value = plan();
        value.verification_commands =
            vec![CommandSpec::new("bash", vec!["-c".into(), "true".into()])];
        assert!(validate_plan(&value).is_err());
    }

    #[test]
    fn rejects_unsafe_command_arguments() {
        for command in [
            CommandSpec::new(
                "cargo",
                vec![
                    "test".into(),
                    "--config".into(),
                    "credential-process=true".into(),
                ],
            ),
            CommandSpec::new(
                "cargo",
                vec![
                    "test".into(),
                    "--manifest-path".into(),
                    "/tmp/Cargo.toml".into(),
                ],
            ),
            CommandSpec::new("git", vec!["diff".into(), "../outside".into()]),
            CommandSpec::new("git", vec!["diff".into(), "--output=/tmp/outside".into()]),
        ] {
            let mut value = plan();
            value.verification_commands = vec![command];
            assert!(normalize_plan(&value).is_err());
        }
    }

    #[test]
    fn normalizes_simple_bash_commands_to_direct_execution() {
        let mut value = plan();
        value.workers[0].allowed_commands = vec![CommandSpec::new(
            "bash",
            vec!["-lc".into(), "cargo test -p task-model".into()],
        )];
        value.verification_commands = vec![CommandSpec::new(
            "bash",
            vec!["-c".into(), "cargo test --workspace".into()],
        )];

        let normalized = normalize_plan(&value).unwrap();

        assert_eq!(normalized.workers[0].allowed_commands[0].program, "cargo");
        assert_eq!(
            normalized.workers[0].allowed_commands[0].args,
            ["test", "-p", "task-model"]
        );
        assert_eq!(normalized.verification_commands[0].program, "cargo");
        assert_eq!(
            normalized.verification_commands[0].args,
            ["test", "--workspace"]
        );
        assert_eq!(value.verification_commands[0].program, "bash");
    }

    #[test]
    fn rejects_shell_chaining_inside_bash_commands() {
        let mut value = plan();
        value.verification_commands = vec![CommandSpec::new(
            "bash",
            vec!["-lc".into(), "cargo test --workspace && git push".into()],
        )];
        assert!(normalize_plan(&value).is_err());
    }

    #[test]
    fn rejects_non_allowlisted_programs_inside_bash_commands() {
        let mut value = plan();
        value.verification_commands = vec![CommandSpec::new(
            "bash",
            vec!["-c".into(), "curl https://example.com".into()],
        )];
        assert!(normalize_plan(&value).is_err());
    }

    #[test]
    fn rejects_reserved_ownership() {
        let mut value = plan();
        value.workers[0].ownership = vec![".git/config".into()];
        assert!(validate_plan(&value).is_err());
    }
}
