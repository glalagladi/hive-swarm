import asyncio
import json
import os
import sys
import threading
from dataclasses import asdict, is_dataclass
from pathlib import Path
from typing import Any
from uuid import UUID

from mistralai import agents
from mistralai.vibe.harness.runtime.completion.providers.ollama import OllamaCompletionConfig
from mistralai.vibe.harness.runtime.completion.providers.openai import OpenAICompletionConfig
from pydantic import BaseModel

from .config import SidecarConfig
from .schemas import CoordinatorPlan, VerificationReport
from .tools import WorkerContext, set_event_sink, tools_for_role


def _serialize(value: Any) -> Any:
    if isinstance(value, BaseModel):
        return _serialize(value.model_dump(mode="python"))
    if hasattr(value, "model_dump"):
        return _serialize(value.model_dump(mode="python"))
    if is_dataclass(value) and not isinstance(value, type):
        return _serialize(asdict(value))
    if isinstance(value, dict):
        return {str(key): _serialize(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_serialize(item) for item in value]
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    if isinstance(value, (Path, UUID)):
        return str(value)
    return str(value)


def _redact(value: str) -> str:
    for name in ("MISTRAL_API_KEY", "OPENAI_API_KEY", "HIVE_LLAMA_CPP_API_KEY"):
        key = os.environ.get(name)
        if key:
            value = value.replace(key, "[redacted]")
    return value


def _safe_error(error: BaseException) -> str:
    message = str(error) or type(error).__name__
    return _redact(message)[:2000]


def _completion_config(config: SidecarConfig) -> Any:
    if config.provider == "mistral":
        return None
    if config.provider == "ollama":
        return OllamaCompletionConfig(
            model=config.model,
            base_url=config.base_url or "http://127.0.0.1:11434",
        )
    return OpenAICompletionConfig(
        model=config.model,
        base_url=config.base_url or "http://127.0.0.1:8080/v1",
        api_key_env_var="HIVE_LLAMA_CPP_API_KEY",
    )


class SidecarRuntime:
    def __init__(self, config: SidecarConfig) -> None:
        self.config = config
        self.session: agents.Session | None = None
        self.current_turn: agents.Turn | None = None
        self.follow_task: asyncio.Task | None = None
        self.commands: asyncio.Queue[dict] = asyncio.Queue()
        self.loop: asyncio.AbstractEventLoop | None = None
        self.closing = False
        self.closed_emitted = False
        self.write_lock = threading.Lock()

    def emit(self, value: dict) -> None:
        encoded = json.dumps(_serialize(value), separators=(",", ":"), default=str)
        encoded = _redact(encoded)
        with self.write_lock:
            try:
                sys.stdout.write(encoded + "\n")
                sys.stdout.flush()
            except BrokenPipeError:
                self.closing = True

    def show(self, event: agents.Event) -> None:
        payload = _serialize(event)
        if isinstance(payload, dict):
            payload["event_type"] = type(event).__name__
        else:
            payload = {"value": payload, "event_type": type(event).__name__}
        self.emit({"type": "agent_event", "event": payload})

    async def start(self) -> None:
        self.loop = asyncio.get_running_loop()
        set_event_sink(self.emit)
        context = WorkerContext(
            run_id=str(self.config.run_id),
            worker_name=self.config.name,
            workspace=self.config.workspace,
            ownership=self.config.ownership,
            allowed_commands=self.config.allowed_commands,
            database_path=self.config.database_path,
            read_only=self.config.read_only,
            max_command_seconds=self.config.max_command_seconds,
        )
        options: dict[str, Any] = {
            "model": self.config.model,
            "name": f"hive-{self.config.role}-{self.config.name}",
            "instructions": self.config.instructions,
            "tools": tools_for_role(self.config.role, self.config.read_only),
            "permission_mode": self.config.approval_mode,
            "builtins": agents.Builtins(
                subagents=False,
                programmatic_tool_calling=False,
            ),
            "tool_errors": "hide",
            "max_iterations": 40,
        }
        if self.config.role == "coordinator":
            options["output_type"] = CoordinatorPlan
        elif self.config.role == "verifier":
            options["output_type"] = VerificationReport
        completion = _completion_config(self.config)
        if completion is not None:
            options["completion"] = completion
        agent = agents.Agent(**options)
        self.session = await agent.start_session(
            session_inputs={WorkerContext.input_id: context}
        )
        self.emit({"type": "ready", "session_id": self.session.id})
        self._start_stdin_reader()
        await self._handle({
            "type": "message",
            "content": self.config.initial_prompt,
            "command_id": "initial",
        })

    def _start_stdin_reader(self) -> None:
        def read() -> None:
            try:
                for raw in sys.stdin.buffer:
                    try:
                        command = json.loads(raw)
                    except (json.JSONDecodeError, UnicodeDecodeError) as error:
                        command = {"type": "_input_error", "error": _safe_error(error)}
                    self.loop.call_soon_threadsafe(self.commands.put_nowait, command)
            finally:
                self.loop.call_soon_threadsafe(self.commands.put_nowait, {"type": "eof"})

        threading.Thread(target=read, daemon=True).start()

    def _start_follow(self, turn: agents.Turn) -> None:
        self.current_turn = turn
        if self.follow_task is None or self.follow_task.done():
            self.follow_task = asyncio.create_task(self._follow(turn))
            self.follow_task.add_done_callback(self._follow_done)

    def _follow_done(self, task: asyncio.Task) -> None:
        if not task.cancelled():
            task.exception()
        assert self.loop is not None
        self.loop.call_soon_threadsafe(
            self.commands.put_nowait,
            {"type": "_follow_done"},
        )

    async def _follow(self, turn: agents.Turn) -> None:
        try:
            state = await turn.result(on_event=self.show)
            while isinstance(state, agents.Blocked):
                state = await turn.result(after=state, on_event=self.show)
            self.emit({
                "type": "turn_finished",
                "outcome": type(state).__name__,
                "state": _serialize(state),
            })
        except asyncio.CancelledError:
            raise
        except Exception as error:
            message = _safe_error(error)
            self.emit({"type": "error", "message": message, "fatal": False})
            self.emit({
                "type": "turn_finished",
                "outcome": "Failed",
                "state": {"error": message},
            })

    async def _handle(self, command: dict) -> bool:
        command_type = command.get("type")
        command_id = command.get("command_id")
        if command_type == "_follow_done":
            return True
        if command_type == "_input_error":
            self.emit({
                "type": "error",
                "message": command.get("error", "Invalid input"),
                "fatal": False,
            })
            return True
        if command_type in {"close", "eof"}:
            if command_id is not None:
                self.emit({"type": "command_result", "command_id": command_id, "ok": True})
            await self.shutdown()
            return False
        if self.session is None:
            raise RuntimeError("Session is not started")
        if command_type == "message":
            content = command.get("content", "")
            if not content.strip():
                raise ValueError("Message content is empty")
            turn = await self.session.send_message(content)
            self._start_follow(turn)
            self.emit({"type": "command_result", "command_id": command_id, "ok": True})
            return True
        if command_type == "interrupt":
            if self.current_turn is None:
                raise ValueError("No active turn")
            result = await self.current_turn.interrupt()
            self.emit({
                "type": "command_result",
                "command_id": command_id,
                "ok": True,
                "result": _serialize(result),
            })
            return True
        if command_type == "answer":
            allow = bool(command.get("allow", False))
            reason = command.get("reason")
            answer = agents.AllowApproval() if allow else (
                agents.DenyApproval(reason=reason) if reason else agents.DenyApproval()
            )
            turn = self.session.turn(command["turn_id"])
            result = await turn.answer(command["callback_id"], answer)
            self.emit({
                "type": "command_result",
                "command_id": command_id,
                "ok": True,
                "result": _serialize(result),
            })
            return True
        raise ValueError(f"Unknown command type: {command_type}")

    async def shutdown(self) -> None:
        if self.closing and self.closed_emitted:
            return
        self.closing = True
        if self.session is not None:
            try:
                await self.session.cancel()
            except Exception as error:
                self.emit({
                    "type": "error",
                    "message": _safe_error(error),
                    "fatal": False,
                })
        if self.follow_task is not None:
            try:
                await self.follow_task
            except (Exception, asyncio.CancelledError):
                pass
        if not self.closed_emitted:
            self.closed_emitted = True
            self.emit({"type": "closed"})
        set_event_sink(None)

    async def run(self) -> None:
        try:
            await self.start()
            while True:
                command = await self.commands.get()
                try:
                    if not await self._handle(command):
                        break
                except Exception as error:
                    self.emit({
                        "type": "command_result",
                        "command_id": command.get("command_id"),
                        "ok": False,
                        "error": _safe_error(error),
                    })
        except Exception as error:
            self.emit({
                "type": "error",
                "message": _safe_error(error),
                "fatal": True,
            })
        finally:
            await self.shutdown()
