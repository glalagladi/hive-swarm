import asyncio
import json
import os
import sqlite3
from pathlib import Path
from typing import Annotated, Callable

from mistralai import agents
from pydantic import BaseModel, Field

from .config import CommandSpec

MAX_FILE_BYTES = 262_144
MAX_OUTPUT_CHARS = 32_768
SENSITIVE_NAMES = {".git", ".hive", ".env", ".netrc", ".npmrc", ".pypirc", "id_rsa"}
UNSAFE_ARGUMENTS = {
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
}


class WorkerContext(agents.SessionInput):
    input_id = "hive.worker_context"

    run_id: str
    worker_name: str
    workspace: Path
    ownership: list[str]
    allowed_commands: list[CommandSpec]
    database_path: Path
    read_only: bool
    max_command_seconds: int


class ToolStatus(BaseModel):
    ok: bool
    message: str


class FileResult(BaseModel):
    path: str
    content: str


class EntriesResult(BaseModel):
    path: str
    entries: list[str]


class CommandResult(BaseModel):
    program: str
    args: list[str]
    exit_code: int
    stdout: str
    stderr: str
    timed_out: bool


class BoardEntry(BaseModel):
    author: str
    content: str
    mentions: list[str]
    created_at: int


class BoardEntries(BaseModel):
    entries: list[BoardEntry]


_event_sink: Callable[[dict], None] | None = None


def set_event_sink(sink: Callable[[dict], None] | None) -> None:
    global _event_sink
    _event_sink = sink


def _sensitive(path: Path) -> bool:
    for part in path.parts:
        lowered = part.lower()
        if lowered in SENSITIVE_NAMES or lowered.startswith(".env."):
            return True
        if lowered.endswith((".pem", ".key")):
            return True
    return False


def _resolved(context: WorkerContext, value: str, write: bool = False) -> Path:
    relative = Path(value)
    if relative.is_absolute():
        raise agents.ToolError("Absolute paths are not allowed")
    root = context.workspace.resolve()
    candidate = (root / relative).resolve()
    try:
        normalized = candidate.relative_to(root)
    except ValueError as error:
        raise agents.ToolError("Path leaves the assigned workspace") from error
    if _sensitive(normalized):
        raise agents.ToolError("Sensitive paths are not available")
    if write:
        if context.read_only:
            raise agents.ToolError("This agent is read-only")
        allowed = False
        for owned in context.ownership:
            owner = Path(owned)
            if owner.is_absolute():
                raise agents.ToolError("Ownership paths must be relative")
            owner_path = (root / owner).resolve()
            try:
                owner_path.relative_to(root)
            except ValueError as error:
                raise agents.ToolError("Ownership path leaves the workspace") from error
            if candidate == owner_path or owner_path in candidate.parents:
                allowed = True
                break
        if not allowed:
            raise agents.ToolError("Path is outside this worker's ownership")
    return candidate


def _read_text(context: WorkerContext, path: str) -> tuple[Path, str]:
    resolved = _resolved(context, path)
    if not resolved.is_file():
        raise agents.ToolError(f"File not found: {path}")
    if resolved.stat().st_size > MAX_FILE_BYTES:
        raise agents.ToolError("File exceeds the 256 KiB tool limit")
    try:
        return resolved, resolved.read_text(encoding="utf-8")
    except UnicodeDecodeError as error:
        raise agents.ToolError("File is not UTF-8 text") from error


@agents.tool(name="hive_list_files", description="List files and directories inside the assigned workspace", model_access="direct")
def list_files(
    path: str,
    context: Annotated[WorkerContext, agents.Depends()],
) -> EntriesResult:
    resolved = _resolved(context, path)
    if not resolved.is_dir():
        raise agents.ToolError(f"Directory not found: {path}")
    entries = []
    for entry in sorted(resolved.iterdir(), key=lambda item: item.name):
        if _sensitive(Path(entry.name)):
            continue
        entries.append(entry.name + ("/" if entry.is_dir() else ""))
        if len(entries) >= 200:
            break
    return EntriesResult(path=path, entries=entries)


@agents.tool(name="hive_read_file", description="Read a UTF-8 file inside the assigned workspace", model_access="direct")
def read_file(
    path: str,
    context: Annotated[WorkerContext, agents.Depends()],
) -> FileResult:
    resolved, content = _read_text(context, path)
    return FileResult(path=str(resolved.relative_to(context.workspace.resolve())), content=content)


@agents.tool(name="hive_write_file", description="Write a UTF-8 file inside this worker's owned paths", model_access="direct")
def write_file(
    path: str,
    content: str,
    context: Annotated[WorkerContext, agents.Depends()],
) -> ToolStatus:
    if len(content.encode("utf-8")) > MAX_FILE_BYTES:
        raise agents.ToolError("Content exceeds the 256 KiB tool limit")
    resolved = _resolved(context, path, write=True)
    resolved.parent.mkdir(parents=True, exist_ok=True)
    resolved.write_text(content, encoding="utf-8")
    return ToolStatus(ok=True, message=f"Wrote {path}")


@agents.tool(name="hive_edit_file", description="Replace one exact string in a file inside this worker's owned paths", model_access="direct")
def edit_file(
    path: str,
    old_string: str,
    new_string: str,
    context: Annotated[WorkerContext, agents.Depends()],
) -> ToolStatus:
    if not old_string:
        raise agents.ToolError("old_string must not be empty")
    if len(new_string.encode("utf-8")) > MAX_FILE_BYTES:
        raise agents.ToolError("Content exceeds the 256 KiB tool limit")
    resolved = _resolved(context, path, write=True)
    _, content = _read_text(context, path)
    if content.count(old_string) != 1:
        raise agents.ToolError("old_string must occur exactly once")
    resolved.write_text(content.replace(old_string, new_string), encoding="utf-8")
    return ToolStatus(ok=True, message=f"Updated {path}")


def _validate_command(context: WorkerContext, program: str, args: list[str]) -> None:
    allowed = any(
        program == command.program and args[: len(command.args)] == command.args
        for command in context.allowed_commands
    )
    if not allowed:
        raise agents.ToolError("Command is not allowlisted for this worker")
    for arg in args:
        if (
            "\0" in arg
            or arg in UNSAFE_ARGUMENTS
            or arg.startswith(("--config=", "--output="))
        ):
            raise agents.ToolError("Command argument is not allowed")
        if ".." in Path(arg).parts or Path(arg).is_absolute():
            raise agents.ToolError("Command paths must stay relative to the workspace")


def _command_environment(context: WorkerContext) -> dict[str, str]:
    source_home = os.environ.get("HOME")
    home = context.database_path.parent / "home" / context.worker_name
    home.mkdir(parents=True, exist_ok=True)
    environment = {
        "PATH": os.environ.get("PATH", ""),
        "HOME": str(home),
        "LANG": "C.UTF-8",
        "GIT_CONFIG_NOSYSTEM": "1",
        "CARGO_TERM_COLOR": "never",
    }
    for name in ["RUSTUP_TOOLCHAIN", "TMPDIR"]:
        if name in os.environ:
            environment[name] = os.environ[name]
    for name, directory in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")]:
        value = os.environ.get(name)
        if value is None and source_home is not None:
            candidate = Path(source_home) / directory
            if candidate.is_dir():
                value = str(candidate)
        if value is not None:
            environment[name] = value
    return environment


def _truncate(value: str) -> str:
    if len(value) <= MAX_OUTPUT_CHARS:
        return value
    return value[:MAX_OUTPUT_CHARS] + "\n[output truncated]"


@agents.tool(name="hive_run_command", description="Run one allowlisted program directly without a shell", model_access="direct")
async def run_command(
    program: str,
    args: list[str],
    context: Annotated[WorkerContext, agents.Depends()],
    timeout_seconds: int = 120,
) -> CommandResult:
    _validate_command(context, program, args)
    if timeout_seconds < 1:
        raise agents.ToolError("timeout_seconds must be positive")
    timeout = min(timeout_seconds, context.max_command_seconds)
    process = await asyncio.create_subprocess_exec(
        program,
        *args,
        cwd=context.workspace,
        env=_command_environment(context),
        stdin=asyncio.subprocess.DEVNULL,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
    )
    timed_out = False
    try:
        stdout, stderr = await asyncio.wait_for(process.communicate(), timeout=timeout)
    except TimeoutError:
        timed_out = True
        process.kill()
        stdout, stderr = await process.communicate()
    return CommandResult(
        program=program,
        args=args,
        exit_code=124 if timed_out else process.returncode,
        stdout=_truncate(stdout.decode("utf-8", errors="replace")),
        stderr=_truncate(stderr.decode("utf-8", errors="replace")),
        timed_out=timed_out,
    )


@agents.tool(name="hive_read_board", description="Read the latest shared-board posts for this run", model_access="direct")
def read_board(
    context: Annotated[WorkerContext, agents.Depends()],
) -> BoardEntries:
    uri = f"file:{context.database_path}?mode=ro"
    connection = sqlite3.connect(uri, uri=True)
    try:
        rows = connection.execute(
            "SELECT author, content, mentions, created_at FROM board_posts "
            "WHERE run_id = ? ORDER BY created_at DESC, rowid DESC LIMIT 30",
            (context.run_id,),
        ).fetchall()
    finally:
        connection.close()
    entries = [
        BoardEntry(
            author=author,
            content=content,
            mentions=json.loads(mentions),
            created_at=created_at,
        )
        for author, content, mentions, created_at in reversed(rows)
    ]
    return BoardEntries(entries=entries)


@agents.tool(name="hive_post_board", description="Post an update to the shared board with optional worker mentions", model_access="direct")
def post_board(
    content: str,
    mentions: list[str],
    context: Annotated[WorkerContext, agents.Depends()],
) -> ToolStatus:
    if not content.strip() or len(content) > 8000:
        raise agents.ToolError("Board content must contain 1 to 8000 characters")
    if len(mentions) > 20:
        raise agents.ToolError("At most 20 mentions are allowed")
    normalized = [mention.removeprefix("@") for mention in mentions]
    if _event_sink is None:
        raise agents.ToolError("Board is unavailable")
    _event_sink({
        "type": "board_post",
        "author": context.worker_name,
        "content": content,
        "mentions": normalized,
    })
    return ToolStatus(ok=True, message="Posted to the shared board")


def tools_for_role(role: str, read_only: bool) -> list:
    tools = [list_files, read_file, read_board, post_board]
    if not read_only:
        tools.extend([write_file, edit_file])
    if role != "coordinator":
        tools.append(run_command)
    return tools
