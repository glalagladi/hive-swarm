import json
import os
import sqlite3
import subprocess
from dataclasses import dataclass
from pathlib import Path

import pytest
from mistralai import agents
from mistralai.vibe_agents.sdk.client.approval_requests import ApprovalRequest, ApprovalTool
from mistralai.vibe_agents.sdk.client.events import CallbackOpened
from mistralai.vibe_agents.sdk.client.records import OpenApproval

from hive_sidecar.config import CommandSpec, SidecarConfig
from hive_sidecar.runtime import _safe_error, _serialize
from hive_sidecar.schemas import VerificationReport
from hive_sidecar.tools import (
    WorkerContext,
    _command_environment,
    edit_file,
    list_files,
    post_board,
    read_board,
    read_file,
    run_command,
    set_event_sink,
    tools_for_role,
    write_file,
)


def make_context(tmp_path: Path, read_only: bool = False) -> WorkerContext:
    workspace = tmp_path / "workspace"
    (workspace / "src").mkdir(parents=True, exist_ok=True)
    (workspace / "src" / "lib.rs").write_text("pub fn value() -> u8 { 1 }\n")
    return WorkerContext(
        run_id="run-one",
        worker_name="worker-one",
        workspace=workspace,
        ownership=["src"],
        allowed_commands=[CommandSpec(program="git", args=["status"])],
        database_path=tmp_path / "hive.db",
        read_only=read_only,
        max_command_seconds=10,
    )


def test_read_list_write_and_edit_stay_inside_ownership(tmp_path):
    context = make_context(tmp_path)
    assert "src/" in list_files(".", context).entries
    assert "value" in read_file("src/lib.rs", context).content
    write_file("src/new.rs", "pub fn new() -> u8 { 2 }\n", context)
    edit_file("src/new.rs", "2", "3", context)
    assert "3" in read_file("src/new.rs", context).content
    with pytest.raises(agents.ToolError):
        write_file("README.md", "outside\n", context)
    with pytest.raises(agents.ToolError):
        read_file("../outside", context)


def test_read_only_and_sensitive_files_are_denied(tmp_path):
    context = make_context(tmp_path, read_only=True)
    (context.workspace / ".env").write_text("secret")
    with pytest.raises(agents.ToolError):
        write_file("src/new.rs", "no", context)
    with pytest.raises(agents.ToolError):
        read_file(".env", context)


def test_symlink_escape_is_denied(tmp_path):
    context = make_context(tmp_path)
    outside = tmp_path / "outside"
    outside.mkdir()
    (context.workspace / "src" / "link").symlink_to(outside, target_is_directory=True)
    with pytest.raises(agents.ToolError):
        write_file("src/link/escape.txt", "no", context)


def test_command_environment_preserves_rust_tools_without_credentials(tmp_path, monkeypatch):
    source_home = tmp_path / "source-home"
    (source_home / ".cargo").mkdir(parents=True)
    (source_home / ".rustup").mkdir()
    monkeypatch.setenv("HOME", str(source_home))
    monkeypatch.delenv("CARGO_HOME", raising=False)
    monkeypatch.delenv("RUSTUP_HOME", raising=False)
    monkeypatch.setenv("MISTRAL_API_KEY", "secret-test-value")
    context = make_context(tmp_path)

    environment = _command_environment(context)

    assert environment["CARGO_HOME"] == str(source_home / ".cargo")
    assert environment["RUSTUP_HOME"] == str(source_home / ".rustup")
    assert environment["HOME"] != str(source_home)
    assert "MISTRAL_API_KEY" not in environment


@pytest.mark.asyncio
async def test_command_allowlist_and_arguments_are_enforced(tmp_path):
    context = make_context(tmp_path)
    subprocess.run(["git", "init", "-b", "main"], cwd=context.workspace, check=True, capture_output=True)
    with pytest.raises(agents.ToolError):
        await run_command("git", ["diff"], context)
    with pytest.raises(agents.ToolError):
        await run_command("git", ["status", "-c", "core.editor=false"], context)


@pytest.mark.asyncio
async def test_command_output_and_paths_are_enforced(tmp_path):
    context = make_context(tmp_path).model_copy(update={
        "allowed_commands": [CommandSpec(program="git", args=["diff"])],
    })
    for args in [
        ["--output", str(tmp_path / "outside")],
        [f"--output={tmp_path / 'outside'}"],
        ["../outside"],
    ]:
        with pytest.raises(agents.ToolError):
            await run_command("git", args, context)


@pytest.mark.asyncio
async def test_allowlisted_command_runs_without_shell(tmp_path):
    context = make_context(tmp_path)
    subprocess.run(["git", "init", "-b", "main"], cwd=context.workspace, check=True, capture_output=True)
    result = await run_command("git", ["status", "--short"], context, 10)
    assert result.exit_code == 0
    assert result.timed_out is False


@pytest.mark.asyncio
async def test_command_timeout_is_reported(tmp_path, monkeypatch):
    context = make_context(tmp_path).model_copy(update={"max_command_seconds": 1})
    binary = tmp_path / "bin"
    binary.mkdir()
    executable = binary / "git"
    executable.write_text("#!/bin/sh\nsleep 2\n")
    executable.chmod(0o755)
    monkeypatch.setenv("PATH", f"{binary}{os.pathsep}{os.environ['PATH']}")
    result = await run_command("git", ["status"], context, 1)
    assert result.exit_code == 124
    assert result.timed_out is True


def test_board_post_and_read(tmp_path):
    context = make_context(tmp_path)
    connection = sqlite3.connect(context.database_path)
    connection.execute(
        "CREATE TABLE board_posts (id TEXT, run_id TEXT, author_id TEXT, author TEXT, content TEXT, mentions TEXT, created_at INTEGER)"
    )
    connection.execute(
        "INSERT INTO board_posts VALUES (?, ?, ?, ?, ?, ?, ?)",
        ("post-one", "run-one", "author-one", "worker-one", "hello", json.dumps(["all"]), 1),
    )
    connection.commit()
    connection.close()
    emitted = []
    set_event_sink(emitted.append)
    result = post_board("progress", ["@worker-two"], context)
    set_event_sink(None)
    assert result.ok is True
    assert emitted[0]["mentions"] == ["worker-two"]
    assert read_board(context).entries[0].content == "hello"


def test_role_tools_limit_writes_and_commands():
    coordinator = tools_for_role("coordinator", True)
    verifier = tools_for_role("verifier", True)
    worker = tools_for_role("worker", False)
    assert write_file not in coordinator
    assert run_command not in coordinator
    assert write_file not in verifier
    assert run_command in verifier
    assert write_file in worker


def test_config_accepts_rust_shape():
    config = SidecarConfig.model_validate({
        "run_id": "018f2f70-0000-7000-8000-000000000000",
        "name": "worker-one",
        "role": "worker",
        "model": "mistral-large-latest",
        "instructions": "Implement",
        "initial_prompt": "Build it",
        "workspace": "/tmp/workspace",
        "ownership": ["src"],
        "allowed_commands": [{"program": "cargo", "args": ["test"]}],
        "approval_mode": "auto",
        "read_only": False,
        "database_path": "/tmp/hive.db",
        "max_command_seconds": 120,
        "branch": None,
    })
    assert config.name == "worker-one"


def test_dataclass_serialization_preserves_fields():
    @dataclass
    class State:
        text: str
        output: dict

    assert _serialize(State(text="done", output={"passed": True})) == {
        "text": "done",
        "output": {"passed": True},
    }


def test_approval_serialization_supports_python_tools():
    tool = ApprovalTool(
        id="client.hive_list_files",
        name="client.hive_list_files",
        kind="client",
        definition=list_files,
    )
    request = ApprovalRequest(
        tool=tool,
        title="Allow list files?",
        input={"path": "."},
    )
    callback = OpenApproval(
        id="callback-one",
        session_id="session-one",
        turn_id="turn-one",
        kind="approval",
        title="Allow list files?",
        request=request,
    )
    event = CallbackOpened(
        id="event-one",
        session_id="session-one",
        turn_id="turn-one",
        callback=callback,
    )

    serialized = _serialize(event)

    assert serialized["callback"]["request"]["input"] == {"path": "."}
    assert "hive_list_files" in serialized["callback"]["request"]["tool"]["definition"]


def test_verification_report_is_bounded():
    with pytest.raises(ValueError):
        VerificationReport(passed=True, summary="x" * 501)
    with pytest.raises(ValueError):
        VerificationReport(passed=False, summary="failed", failures=["failure"] * 11)


def test_error_redaction_removes_api_key(monkeypatch):
    monkeypatch.setenv("MISTRAL_API_KEY", "secret-test-value")
    message = _safe_error(RuntimeError("failed with secret-test-value"))
    assert "secret-test-value" not in message
    assert "[redacted]" in message
