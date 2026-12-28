import json
import sys
import uuid


def emit(value):
    sys.stdout.write(json.dumps(value, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def event(event_type, **values):
    payload = {"event_type": event_type, "id": str(uuid.uuid4())}
    payload.update(values)
    emit({"type": "agent_event", "event": payload})


def finished(outcome, output=None):
    emit({
        "type": "turn_finished",
        "outcome": outcome,
        "state": {"output": output, "text": output if isinstance(output, str) else None},
    })


def invalid_plan():
    return {
        "task": "invalid task",
        "workers": [{
            "name": "invalid",
            "role": "implementation",
            "objective": "Use an unavailable command",
            "ownership": ["src"],
            "done_criteria": "Invalid command runs",
            "allowed_commands": [{"program": "uuidgen", "args": []}],
        }],
        "verification_commands": [{"program": "uuidgen", "args": []}],
    }


def valid_plan():
    return {
        "task": "repaired task",
        "workers": [{
            "name": "worker",
            "role": "implementation",
            "objective": "Run the tests",
            "ownership": ["src"],
            "done_criteria": "Tests pass",
            "allowed_commands": [{"program": "cargo", "args": ["test"]}],
        }],
        "verification_commands": [{"program": "cargo", "args": ["test", "--workspace"]}],
    }


config = json.loads(sys.stdin.buffer.readline())
emit({"type": "ready", "session_id": f"fake-{uuid.uuid4()}"})
event("TurnStarted", turn_id="fake-turn")
if "exit" in config["initial_prompt"]:
    sys.exit(0)
if "wait" not in config["initial_prompt"]:
    output = None
    if config["role"] == "coordinator":
        if "needs-repair" in config["initial_prompt"] or "always-invalid" in config["initial_prompt"]:
            output = invalid_plan()
        else:
            output = {
                "task": config["initial_prompt"],
                "workers": [],
                "verification_commands": [{"program": "cargo", "args": ["test", "--workspace"]}],
            }
    finished("Completed", output)

for raw in sys.stdin.buffer:
    command = json.loads(raw)
    command_type = command.get("type")
    command_id = command.get("command_id")
    if command_type == "close":
        emit({"type": "command_result", "command_id": command_id, "ok": True})
        emit({"type": "closed"})
        break
    if command_type == "message":
        content = command.get("content", "")
        emit({"type": "command_result", "command_id": command_id, "ok": True})
        event("TurnStarted", turn_id="fake-turn", content=content)
        if content.startswith("publish:"):
            _, target, message = content.split(":", 2)
            emit({
                "type": "board_post",
                "author": config["name"],
                "content": message,
                "mentions": [target],
            })
        event("EntryCompleted", content=content)
        output = content
        if config["role"] == "coordinator" and "needs-repair" in config["initial_prompt"]:
            output = valid_plan()
        elif config["role"] == "coordinator" and "always-invalid" in config["initial_prompt"]:
            output = invalid_plan()
        finished("Completed", output)
    elif command_type == "interrupt":
        emit({"type": "command_result", "command_id": command_id, "ok": True})
        finished("Interrupted")
    elif command_type == "answer":
        emit({"type": "command_result", "command_id": command_id, "ok": True, "result": "answered"})
    else:
        emit({"type": "command_result", "command_id": command_id, "ok": False, "error": "unknown command"})
