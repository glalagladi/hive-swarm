# Hive Swarm

Hive Swarm is a local-first desktop workspace for coordinating Mistral Studio Agent sessions on a shared coding task. A coordinator divides work into disjoint assignments, independent worker sessions implement them in separate Git worktrees, and a verifier reviews and tests the integrated result.

The planned application uses a Rust supervisor and Tauri desktop backend, a React/TypeScript interface, and a small Python sidecar for the Mistral Studio Agents SDK. Worker sessions can be inspected, messaged, interrupted, and cancelled individually. Runs, transcripts, and shared-board messages are stored locally.

Development is gated in two stages:

1. Prove the supervisor, sidecar, lifecycle commands, Git integration, and verification flow against an included multi-crate Rust task-tracker fixture.
2. Add the desktop interface only after deterministic tests and a real Studio smoke run pass.

Hive Swarm is local-first. Agents do not push commits or open pull requests automatically, and API credentials remain in the user's local environment.
