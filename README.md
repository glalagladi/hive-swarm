# Hive Swarm

Hive Swarm is a local-first workspace for coordinating Mistral Studio Agent sessions on a shared coding task. A coordinator divides work into disjoint assignments, independent worker sessions implement them in separate Git worktrees, and an independent verifier reviews and tests the integrated result.

The application uses a Rust supervisor and Git integration, a Tauri/React desktop interface, and a Python sidecar for the Mistral Studio Agents SDK. Workers can be inspected, messaged, interrupted, approved, and closed individually. Runs, transcripts, shared-board messages, and verification evidence are stored in SQLite.

## Status

The supervisor, sidecar, CLI, Git integration, task-tracker fixture, and desktop interface are implemented. The desktop includes task composition, plan review, a live hexagonal worker comb, a shared board, transcripts, tool approvals, worker controls, run history, diff review, and verification evidence. Installers are not configured yet; run the app from source.

Verification completed with:

- 27 Rust tests, 14 Python sidecar tests, and 6 frontend tests
- A real Tauri desktop run with a coordinator that stayed alive after planning and accepted message/interrupt commands
- Three real ask-mode workers with approvals answered through the desktop
- Integration, an independent verifier, and all 13 fixture tests passing
- Saved diff and verification views, exact run deep-links, individual close with two surviving workers, and full swarm shutdown
- A feature-enabled release build launched with its embedded frontend at `tauri://localhost`

## Architecture

Each agent runs in its own Python process and communicates with Rust over stdio JSONL. These are independent supervised Agent sessions, not native parent-child Studio subagents. This distinction permits permanent cancellation of one worker without cancelling the rest of the swarm.

Rust validates plan ownership and commands, creates worktrees, persists events, routes board mentions, integrates branches, and runs deterministic verification. Agents never push commits or open pull requests.

Board mentions reach active workers immediately. Idle workers receive a persistent transcript mention without being reactivated, which prevents acknowledgement loops; direct user messages can still wake them.

File tools enforce resolved-path containment, write ownership, sensitive-file denial, and size limits. Commands execute directly without a shell and must match an allowlisted prefix. Subprocess environments omit API credentials. Allowlisted build and test commands still execute project code on the host, so use Hive only with repositories you trust.

## Requirements

- Rust with `rustfmt` and `clippy`
- Python 3.12 or 3.13 and `uv`
- Git
- Node.js 22 or newer
- `MISTRAL_API_KEY` in your local environment
- Tauri 2 system dependencies for your operating system

On Debian or Ubuntu, install the Linux build dependencies with:

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  pkg-config build-essential libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libxdo-dev libssl-dev
```

Do not commit or share your API key.

## Desktop development

Install the frontend dependencies once:

```bash
npm install --prefix crates/hive-desktop/ui
```

Start Vite in one terminal, bound only to loopback:

```bash
npm run dev --prefix crates/hive-desktop/ui -- --host 127.0.0.1
```

Start the desktop app in another terminal:

```bash
cargo run -p hive-desktop
```

For a release binary with the frontend embedded, run:

```bash
npm run build --prefix crates/hive-desktop/ui
cargo build --release -p hive-desktop --features custom-protocol
./target/release/hive-desktop
```

The explicit browser preview at `http://127.0.0.1:1420/?mock=1` uses fixture data only. Normal desktop use invokes the real Rust backend.

## Deterministic checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --test-threads=1
cd sidecar
uv run pytest -q
cd ../crates/hive-desktop/ui
npm run typecheck
npm test
npm run build
npm audit --audit-level=moderate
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
