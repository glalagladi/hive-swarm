# Hive Swarm

Hive Swarm is a local-first workspace for coordinating Mistral Studio Agent sessions on a shared coding task. A coordinator divides work into disjoint assignments, independent worker sessions implement them in separate Git worktrees, and a verifier reviews and tests the integrated result.

The application uses a Rust supervisor, a planned Tauri/React desktop interface, and a Python sidecar for the Mistral Studio Agents SDK. Worker sessions can be inspected, messaged, interrupted, and cancelled individually. Runs, transcripts, shared-board messages, and verification evidence are stored in SQLite.

## Core status

The supervisor, sidecar, CLI, Git integration, and task-tracker fixture are implemented. The desktop interface has not been started yet.

The core gate has passed with:

- 25 Rust tests and 11 Python sidecar tests
- A real coordinator-generated three-worker plan
- Three real workers implementing the fixture in parallel
- A real independent verifier and 13 passing fixture tests
- A real two-agent lifecycle check where closing one running session left its peer running

## Architecture

Each agent runs in its own Python process and communicates with Rust over stdio JSONL. These are independent supervised Agent sessions, not native parent-child Studio subagents. This distinction permits permanent cancellation of one worker without cancelling the rest of the swarm.

Rust validates plan ownership and commands, creates worktrees, persists events, routes board mentions, integrates branches, and runs deterministic verification. Agents never push commits or open pull requests.

File tools enforce resolved-path containment, write ownership, sensitive-file denial, and size limits. Commands execute directly without a shell and must match an allowlisted prefix. Subprocess environments omit API credentials. Allowlisted build and test commands still execute project code on the host, so use Hive only with repositories you trust.

## Requirements

- Rust with `rustfmt` and `clippy`
- Python 3.12 or 3.13 and `uv`
- Git
- `MISTRAL_API_KEY` in your local environment
- Node.js and Tauri system dependencies when desktop development starts

Do not commit or share your API key.

## Deterministic checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd sidecar
uv run pytest -q
```

## Real fixture checks

Each script copies `fixtures/task-tracker` into an independent temporary Git repository. Your checkout is not modified, and worker worktrees are preserved for review.

```bash
scripts/smoke-fixture.sh plan
scripts/smoke-fixture.sh smoke
scripts/smoke-fixture.sh lifecycle
```

`plan` asks a real coordinator to decompose the fixture. `smoke` runs the included disjoint plan through three workers, integration, an independent verifier, and deterministic tests. `lifecycle` starts two real sessions, closes one while both are running, and checks that the other finishes.

Parallel agents consume API quota faster than a single agent and may incur Mistral API charges.
