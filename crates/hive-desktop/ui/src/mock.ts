import type {
  DiffReview,
  EventRecord,
  Plan,
  Run,
  RunDetail,
  SettingsView,
} from "./types";

export const mockSettings: SettingsView = {
  provider: "ollama",
  model: "qwen2.5-coder:7b",
  base_url: "http://127.0.0.1:11434",
  plan_timeout: 300,
  verification_timeout: 600,
  command_timeout: 120,
  approval_mode: "ask",
  theme: "highland",
  dark_mode: false,
  repository: "/work/task-tracker",
  has_token: false,
  token_source: "none",
  vault_available: true,
  vault_error: null,
};

export const mockPlan: Plan = {
  task: "Implement the local Rust task tracker according to SPEC.md",
  workers: [
    {
      name: "model-worker",
      role: "Rust domain model implementation",
      objective: "Implement task creation, validation, and status transitions in task-model.",
      ownership: ["crates/task-model"],
      done_criteria: "cargo test -p task-model passes with all existing tests unchanged",
      allowed_commands: [{ program: "cargo", args: ["test", "-p", "task-model"] }],
    },
    {
      name: "store-worker",
      role: "Rust JSON persistence implementation",
      objective: "Implement JSON loading, saving, id assignment, and persistence in task-store.",
      ownership: ["crates/task-store"],
      done_criteria: "cargo test -p task-store passes with all existing tests unchanged",
      allowed_commands: [{ program: "cargo", args: ["test", "-p", "task-store"] }],
    },
    {
      name: "cli-worker",
      role: "Rust command-line implementation",
      objective: "Implement add, list, and advance command parsing and output in task-cli.",
      ownership: ["crates/task-cli"],
      done_criteria: "cargo test -p task-cli passes with all existing tests unchanged",
      allowed_commands: [{ program: "cargo", args: ["test", "-p", "task-cli"] }],
    },
  ],
  verification_commands: [{ program: "cargo", args: ["test", "--workspace"] }],
};

export const mockRun: Run = {
  id: "16bfe2d2-cd01-43dd-ba7b-e3703e652b8a",
  task: mockPlan.task,
  repository: "/work/task-tracker",
  status: "running",
  plan_json: JSON.stringify(mockPlan),
  integration_workspace: null,
  created_at: "2026-12-28T11:45:43.337Z",
  base_commit: "72bf419d7f2f37b9f38f28f26f6f36f52f0d76f2",
};

export const mockDetail: RunDetail = {
  run: mockRun,
  workers: [
    {
      id: "60bb6306-c20c-43cf-aa42-bb6dabbedd9e",
      run_id: mockRun.id,
      name: "coordinator",
      role: "coordinator",
      status: "idle",
      session_id: "8e9b42ba-0266-424d-bdfa-8177f52a0e4f",
      workspace: "/work/task-tracker",
      branch: null,
      spec_json: "{}",
      created_at: "2026-12-28T11:45:43.337Z",
      updated_at: "2026-12-28T11:46:43.337Z",
    },
    {
      id: "60bb6306-c20c-43cf-aa42-bb6dabbedd9f",
      run_id: mockRun.id,
      name: "model-worker",
      role: "worker",
      status: "idle",
      session_id: "8e9b42ba-0266-424d-bdfa-8177f52a0e4a",
      workspace: "/tmp/hive/model-worker",
      branch: "hive/demo/model-worker",
      spec_json: "{}",
      created_at: "2026-12-28T11:45:43.337Z",
      updated_at: "2026-12-28T11:47:43.337Z",
    },
    {
      id: "b677dfb4-a1dd-4896-8844-346397c13267",
      run_id: mockRun.id,
      name: "store-worker",
      role: "worker",
      status: "running",
      session_id: "7acea830-ff74-4490-8207-e5e57845db95",
      workspace: "/tmp/hive/store-worker",
      branch: "hive/demo/store-worker",
      spec_json: "{}",
      created_at: "2026-12-28T11:45:43.460Z",
      updated_at: "2026-12-28T11:48:43.460Z",
    },
    {
      id: "dda0e8c1-da2c-44b5-88f5-3e6e0308908b",
      run_id: mockRun.id,
      name: "cli-worker",
      role: "worker",
      status: "waiting",
      session_id: "7acea830-ff74-4490-8207-e5e57845db96",
      workspace: "/tmp/hive/cli-worker",
      branch: "hive/demo/cli-worker",
      spec_json: "{}",
      created_at: "2026-12-28T11:45:43.636Z",
      updated_at: "2026-12-28T11:48:43.636Z",
    },
  ],
  board: [
    {
      id: "0c6f3f5d-53f3-4f3f-8e3f-3b57f6d74c01",
      run_id: mockRun.id,
      author_id: "60bb6306-c20c-43cf-aa42-bb6dabbedd9e",
      author: "coordinator",
      content: "Plan accepted. Three workers own separate crates; integration starts after all package tests pass.",
      mentions: ["all"],
      created_at: "2026-12-28T11:46:43.337Z",
    },
    {
      id: "0c6f3f5d-53f3-4f3f-8e3f-3b57f6d74c02",
      run_id: mockRun.id,
      author_id: "60bb6306-c20c-43cf-aa42-bb6dabbedd9f",
      author: "model-worker",
      content: "Model tests pass: 5 passed, 0 failed. Public interfaces and tests are unchanged.",
      mentions: ["coordinator"],
      created_at: "2026-12-28T11:47:43.337Z",
    },
    {
      id: "0c6f3f5d-53f3-4f3f-8e3f-3b57f6d74c03",
      run_id: mockRun.id,
      author_id: "b677dfb4-a1dd-4896-8844-346397c13267",
      author: "store-worker",
      content: "JSON round-trip is working. Running persistence tests before reporting completion.",
      mentions: ["coordinator"],
      created_at: "2026-12-28T11:48:43.460Z",
    },
  ],
  verifications: [],
};

export const mockEvents: EventRecord[] = [
  {
    id: 1,
    run_id: mockRun.id,
    worker_id: "b677dfb4-a1dd-4896-8844-346397c13267",
    kind: "agent_event",
    payload: {
      event: {
        event_type: "EntryCompleted",
        entry: { role: "user", text: "Implement TaskStore according to SPEC.md" },
      },
    },
    created_at: "2026-12-28T11:45:43.460Z",
  },
  {
    id: 2,
    run_id: mockRun.id,
    worker_id: "b677dfb4-a1dd-4896-8844-346397c13267",
    kind: "agent_event",
    payload: {
      event: {
        event_type: "EntryCompleted",
        entry: {
          name: "client.hive_run_command",
          arguments: { program: "cargo", args: ["test", "-p", "task-store"] },
        },
      },
    },
    created_at: "2026-12-28T11:47:43.460Z",
  },
  {
    id: 3,
    run_id: mockRun.id,
    worker_id: "b677dfb4-a1dd-4896-8844-346397c13267",
    kind: "agent_event",
    payload: {
      event: {
        event_type: "EntryCompleted",
        entry: { role: "assistant", text: "JSON round-trip is working. Running persistence tests now." },
      },
    },
    created_at: "2026-12-28T11:48:43.460Z",
  },
  {
    id: 4,
    run_id: mockRun.id,
    worker_id: "dda0e8c1-da2c-44b5-88f5-3e6e0308908b",
    kind: "agent_event",
    payload: {
      event: {
        event_type: "CallbackOpened",
        callback: {
          id: "callback-1",
          turn_id: "turn-1",
          title: "Allow tools.client.hive_run_command?",
          request: { program: "cargo", args: ["test", "-p", "task-cli"] },
        },
      },
    },
    created_at: "2026-12-28T11:48:43.636Z",
  },
];

export const mockDiff: DiffReview = {
  base_commit: mockRun.base_commit!,
  stat: " crates/task-model/src/lib.rs | 24 ++++++++++------\n crates/task-store/src/lib.rs | 38 ++++++++++++++++++++++-----\n crates/task-cli/src/lib.rs | 31 ++++++++++++++++------\n 3 files changed, 67 insertions(+), 26 deletions(-)",
  diff: "diff --git a/crates/task-model/src/lib.rs b/crates/task-model/src/lib.rs\n--- a/crates/task-model/src/lib.rs\n+++ b/crates/task-model/src/lib.rs\n@@ -18,7 +18,10 @@ impl Task {\n     pub fn new(id: TaskId, title: impl Into<String>) -> Result<Self, String> {\n-        todo!()\n+        let title = title.into();\n+        let title = title.trim();\n+        if id.0 == 0 || title.is_empty() {\n+            return Err(\"invalid task\".into());\n+        }\n+        Ok(Self { id, title: title.into(), status: TaskStatus::Todo })\n     }",
  status: "",
};

export const mockRuns: Run[] = [mockRun];
