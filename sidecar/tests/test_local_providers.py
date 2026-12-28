import json
import os
import queue
import subprocess
import sys
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

from hive_sidecar.runtime import _redact

CANARY = "hive-test-cloud-credential"
PLAN = {
    "task": "Test local provider",
    "workers": [
        {
            "name": "local-worker",
            "role": "implementation",
            "objective": "Implement the fixture",
            "ownership": ["src"],
            "done_criteria": "cargo test passes",
            "allowed_commands": [{"program": "cargo", "args": ["test"]}],
        }
    ],
    "verification_commands": [{"program": "cargo", "args": ["test"]}],
}


class RecordedServer:
    def __init__(self) -> None:
        self.requests: list[dict] = []
        self.errors: list[str] = []
        recorded = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self) -> None:
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length)
                try:
                    payload = json.loads(raw)
                    recorded.requests.append(
                        {
                            "path": self.path,
                            "headers": {key.lower(): value for key, value in self.headers.items()},
                            "payload": payload,
                            "raw": raw.decode(),
                        }
                    )
                    if self.path == "/api/chat":
                        chunk = {
                            "model": payload["model"],
                            "message": {"role": "assistant", "content": json.dumps(PLAN)},
                            "done": True,
                            "done_reason": "stop",
                            "prompt_eval_count": 1,
                            "eval_count": 1,
                        }
                        body = (json.dumps(chunk) + "\n").encode()
                        content_type = "application/x-ndjson"
                    elif self.path == "/v1/chat/completions":
                        first = {
                            "id": "chatcmpl-local",
                            "model": payload["model"],
                            "choices": [
                                {
                                    "index": 0,
                                    "delta": {"role": "assistant", "content": json.dumps(PLAN)},
                                }
                            ],
                        }
                        second = {
                            "id": "chatcmpl-local",
                            "model": payload["model"],
                            "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
                            "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
                        }
                        body = (
                            f"data: {json.dumps(first)}\n\n"
                            f"data: {json.dumps(second)}\n\n"
                            "data: [DONE]\n\n"
                        ).encode()
                        content_type = "text/event-stream"
                    else:
                        recorded.errors.append(f"unexpected path: {self.path}")
                        body = b"{}"
                        content_type = "application/json"
                    self.send_response(200)
                    self.send_header("Content-Type", content_type)
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                except Exception as error:
                    recorded.errors.append(f"{type(error).__name__}: {error}")
                    self.send_response(500)
                    self.end_headers()

            def log_message(self, format: str, *args: object) -> None:
                return

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    @property
    def url(self) -> str:
        host, port = self.server.server_address
        return f"http://{host}:{port}"

    def close(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=5)


def run_sidecar(provider: str, base_url: str, workspace: Path) -> list[dict]:
    config = {
        "run_id": str(uuid.uuid4()),
        "name": "coordinator",
        "role": "coordinator",
        "model": "local-test-model",
        "provider": provider,
        "base_url": base_url,
        "instructions": "Return a structured plan",
        "initial_prompt": "Plan one small implementation task",
        "workspace": str(workspace),
        "ownership": [],
        "allowed_commands": [],
        "approval_mode": "auto",
        "read_only": True,
        "database_path": str(workspace / "hive.db"),
        "max_command_seconds": 10,
        "branch": None,
    }
    env = os.environ.copy()
    env["PYTHONUNBUFFERED"] = "1"
    env["MISTRAL_API_KEY"] = CANARY
    env["OPENAI_API_KEY"] = CANARY
    env["HIVE_LLAMA_CPP_API_KEY"] = "local-only"
    process = subprocess.Popen(
        [sys.executable, "-m", "hive_sidecar"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    events: queue.Queue[dict] = queue.Queue()

    def read_output() -> None:
        assert process.stdout is not None
        for line in process.stdout:
            events.put(json.loads(line))

    reader = threading.Thread(target=read_output, daemon=True)
    reader.start()
    received = []
    try:
        assert process.stdin is not None
        process.stdin.write(json.dumps(config) + "\n")
        process.stdin.flush()
        while True:
            try:
                event = events.get(timeout=45)
            except queue.Empty:
                pytest.fail("sidecar did not finish within 45 seconds")
            received.append(event)
            if event.get("type") == "error" and event.get("fatal"):
                pytest.fail(f"sidecar failed: {event.get('message')}")
            if event.get("type") == "turn_finished":
                break
        process.stdin.write(json.dumps({"type": "close", "command_id": "close"}) + "\n")
        process.stdin.flush()
        process.wait(timeout=10)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=5)
        reader.join(timeout=5)
    assert received[-1]["outcome"] == "Completed", received
    return received


@pytest.fixture
def server():
    recorded = RecordedServer()
    yield recorded
    recorded.close()


def test_ollama_completion_runs_without_cloud_credential(server, tmp_path):
    events = run_sidecar("ollama", server.url, tmp_path)

    assert any(event.get("type") == "ready" for event in events)
    assert not server.errors
    assert len(server.requests) == 1
    request = server.requests[0]
    assert request["path"] == "/api/chat"
    assert request["payload"]["model"] == "local-test-model"
    assert request["payload"]["stream"] is True
    assert "format" in request["payload"]
    assert "authorization" not in request["headers"]
    assert CANARY not in request["raw"]
    assert all(CANARY not in value for value in request["headers"].values())


def test_llama_cpp_openai_compatible_completion(server, tmp_path):
    events = run_sidecar("llama_cpp", server.url + "/v1", tmp_path)

    assert any(event.get("type") == "ready" for event in events)
    assert not server.errors
    assert len(server.requests) == 1
    request = server.requests[0]
    assert request["path"] == "/v1/chat/completions"
    assert request["payload"]["model"] == "local-test-model"
    assert request["payload"]["stream"] is True
    assert "response_format" in request["payload"]
    assert request["headers"].get("authorization") == "Bearer local-only"
    assert CANARY not in request["raw"]
    assert all(CANARY not in value for value in request["headers"].values())


def test_error_redaction_covers_every_provider_token(monkeypatch):
    monkeypatch.setenv("MISTRAL_API_KEY", "mistral-test-token")
    monkeypatch.setenv("OPENAI_API_KEY", "openai-test-token")
    monkeypatch.setenv("HIVE_LLAMA_CPP_API_KEY", "llama-test-token")

    redacted = _redact("mistral-test-token openai-test-token llama-test-token")

    assert redacted == "[redacted] [redacted] [redacted]"
