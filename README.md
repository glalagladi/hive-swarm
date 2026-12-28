# Cattle Swarm

Cattle Swarm is a local-first workspace for coordinating independent coding agents on a shared task. A coordinator divides work into disjoint assignments, worker sessions implement them in separate Git worktrees, and an independent verifier reviews and tests the integrated result.

The application uses a Rust supervisor and Git integration, a Tauri/React desktop interface, and a Python sidecar for the Mistral Studio Agents SDK. Mistral cloud, Ollama, and llama.cpp are supported. Workers can be inspected, messaged, interrupted, approved, and closed individually. Runs, transcripts, shared-board messages, and verification evidence are stored in SQLite.

## Status

The supervisor, sidecar, CLI, Git integration, task-tracker fixture, and desktop interface are implemented. The desktop includes task composition, plan review, a live worker comb, a shared board, transcripts, tool approvals, worker controls, run history, diff review, verification evidence, provider settings, secure token controls, and selectable light/dark themes.

Verification completed with:

- 44 Rust tests, 18 Python sidecar tests, and 10 frontend tests
- Real Agents SDK sessions against deterministic loopback Ollama and llama.cpp-compatible servers
- Real Tauri desktop swarms through both local providers using bash-form coordinator output normalized to direct commands, write-only session tokens, honest vault-failure behavior, and credential-free saved specs
- Invalid `uuidgen` coordinator responses repaired through real debug and installed-release desktop sessions with both local providers, plus CLI repair and run-persistence checks
- Frontend typechecking, production builds, and zero npm audit vulnerabilities
- Rendered desktop checks of Highland Light/Dark, Tokyo Night, Catppuccin Latte/Mocha, and the settings dialog
- Real desktop launches through the cached launcher and staged installed release reaching the compose screen in about 1.3 and 1.1 seconds respectively in the verification sandbox
- The installed release and primary `cattle-swarm` command loading the embedded `tauri://localhost` frontend and completing both local-provider swarms through the installed sidecar
- Earlier real desktop swarm lifecycle, integration, fixture, diff, and verification checks

The local-provider protocol tests use loopback servers rather than downloading a model. They verify the actual SDK request/response path, structured output, endpoint selection, and that cloud credentials are not sent to local providers. The startup measurements include WebDriver session creation and are specific to the verification sandbox.

## Install

### Debian 13

```bash
curl -fsSL https://raw.githubusercontent.com/glalagladi/hive-swarm/main/scripts/install-debian.sh | bash
```

The installer uses `apt-get` for the Tauri and credential-storage build libraries and downloads Rust, `uv`, and Node.js from their official sources when they are missing or too old. It builds from source, installs the app and sidecar in `~/.local/share/hive-swarm`, and links `cattle-swarm` into `~/.local/bin`. The previous `hive-swarm` command remains as a compatibility alias. Review [scripts/install-debian.sh](scripts/install-debian.sh) before running it if you want to inspect those steps.

### NixOS

```bash
git clone https://github.com/glalagladi/hive-swarm.git
cd hive-swarm
nix-shell --run 'HIVE_NIX=1 ./scripts/install.sh'
cattle-swarm
```

[shell.nix](shell.nix) supplies Rust, Node.js 22, Python 3.12, `uv`, D-Bus, and the Tauri libraries. During installation, the launcher captures only the required runtime paths and GUI environment. Subsequent launches execute the binary directly instead of re-evaluating `nix-shell`, avoiding repeated multi-second startup delays. Reinstall after changing `shell.nix` or the Nix runtime environment.

The installed sidecar uses its virtualenv Python directly, so spawning an agent does not repeatedly resolve the project through `uv`.

If `~/.local/bin` is not already on your `PATH`, add it before running `cattle-swarm`. The installers also accept `HIVE_INSTALL_ROOT` and `HIVE_BIN_DIR` for a custom prefix.

Internal crate, database, event, and credential-vault identifiers retain their existing `hive-*` names so current runs, settings, and saved tokens remain compatible after the visible rename.

## Model providers and privacy

Open **Settings** to configure the provider, model, base URL, default repository, approval behavior, plan/verification/command timeouts, token, and appearance. No environment variable is required when settings are configured in the GUI.

### Mistral cloud

Select **Mistral cloud**, enter a model such as `mistral-large-latest`, and save a token. `MISTRAL_API_KEY` from the process environment is also supported.

### Ollama

Select **Ollama**. The default base URL is `http://127.0.0.1:11434`, and Cattle Swarm uses Ollama's native `/api/chat` API. For example, with Ollama already installed:

```bash
ollama pull qwen2.5-coder:7b
ollama serve
```

Enter the pulled model name in Settings. Ollama's native provider does not use an API token.

### llama.cpp

Select **llama.cpp** and start `llama-server` with an OpenAI-compatible endpoint bound to loopback:

```bash
llama-server -m /path/to/model.gguf --host 127.0.0.1 --port 8080
```

The default base URL is `http://127.0.0.1:8080/v1`. Set the model name expected by your server. A token is optional; if the server requires one, save it in Settings.

### Token storage

- Non-secret preferences are stored in SQLite.
- Tokens can be saved per provider in the operating system credential vault, using the `local.hive.swarm` service.
- If no vault is available, Cattle Swarm reports that fact and offers an explicit **Session only** choice. Session tokens remain in memory until the app closes.
- Cattle Swarm never silently falls back to plaintext token storage.
- Saved tokens are never returned to the frontend and are not written to settings, `AgentSpec.spec_json`, transcripts, events, or logs.
- Ollama and llama.cpp worker processes do not inherit `MISTRAL_API_KEY` or `OPENAI_API_KEY`. llama.cpp receives only its provider-specific credential, or the non-secret `local-only` placeholder required by the SDK when no token is configured.

### Appearance

Highland Light and Highland Dark use the original Highland cattle artwork and warm neutral palette. Tokyo Night is always dark. Catppuccin uses Latte in light mode and Mocha in dark mode.

## Architecture

Each agent runs in its own Python process and communicates with Rust over stdio JSONL. These are independent supervised Agent sessions, not native parent-child Studio subagents. This distinction permits permanent cancellation of one worker without cancelling the rest of the swarm.

Rust validates plan ownership and commands, creates worktrees, persists events, routes board mentions, integrates branches, and runs deterministic verification. Agents never push commits or open pull requests. Desktop and CLI coordination share the same implementation and save accepted plans to the run.

The coordinator receives the exact command allowlist: Cargo `test`, `check`, `clippy`, `fmt`, and `build`; exact `cargo --version` and `cargo metadata --no-deps --format-version 1` queries; and read-only Git `status`, `diff`, `log`, and `show`. Other programs, including `uuidgen`, are intentionally rejected. An invalid coordinator response is returned to the same session for correction, with at most three attempts total; persistent failures are reported and the coordinator is closed.

Board mentions reach active workers immediately. Idle workers receive a persistent transcript mention without being reactivated, which prevents acknowledgement loops; direct user messages can still wake them.

File tools enforce resolved-path containment, write ownership, sensitive-file denial, and size limits. Commands execute directly without a shell and must match an allowlisted prefix. Simple `bash -c` and `bash -lc` plan entries are parsed and normalized to direct commands; shell chaining, redirection, substitution, and non-allowlisted inner programs are rejected. Cargo config/runner options, absolute or parent paths, and file-output options are rejected in both agent and deterministic verification execution. Subprocess environments omit API credentials unless the selected provider requires them. Allowlisted build and test commands still execute project code on the host, so use Cattle Swarm only with repositories you trust.

## Requirements

- Rust 1.88 or newer with `rustfmt` and `clippy`
- Python 3.12 or 3.13 and `uv`
- Git
- Node.js 22 or newer
- Tauri 2 system dependencies for your operating system
- D-Bus development files for credential-vault support
- Mistral, Ollama, or llama.cpp; no particular provider is required at install time

On Debian or Ubuntu, install the Linux build dependencies with:

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  pkg-config build-essential libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libxdo-dev libssl-dev libdbus-1-dev
```

Do not commit or share your API tokens.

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

Regenerate the Highland application icon with:

```bash
python3 scripts/generate-icon.py
```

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

These CLI fixture scripts use the default Mistral provider and require `MISTRAL_API_KEY`. The desktop GUI can use Mistral, Ollama, or llama.cpp through Settings.

`plan` asks a real coordinator to decompose the fixture. `smoke` runs the included disjoint plan through three workers, integration, an independent verifier, and deterministic tests. `lifecycle` starts two real sessions, closes one while both are running, and checks that the other finishes.

Parallel agents consume provider capacity faster than a single agent. Cloud providers may incur API charges; local providers use your own compute.
