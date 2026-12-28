import { describe, expect, it } from "vitest";
import { approvalFromEvent, commandText, eventView } from "./event";
import type { EventRecord } from "./types";

const event = (payload: unknown): EventRecord => ({
  id: 1,
  run_id: "run",
  worker_id: "worker",
  kind: "agent_event",
  payload,
  created_at: "2026-12-28T11:45:43.337Z",
});

describe("event presentation", () => {
  it("formats commands without a shell", () => {
    expect(commandText({ program: "cargo", args: ["test", "--workspace"] })).toBe(
      "cargo test --workspace",
    );
  });

  it("extracts approval identifiers", () => {
    const value = event({
      event: {
        event_type: "CallbackOpened",
        callback: { id: "callback", turn_id: "turn", title: "Allow test?" },
      },
    });
    expect(approvalFromEvent(value)).toMatchObject({ id: "callback", turn_id: "turn" });
    expect(eventView(value).kind).toBe("approval");
  });

  it("summarizes real SDK approval requests", () => {
    const value = event({
      event: {
        event_type: "CallbackOpened",
        callback: {
          id: "callback",
          turn_id: "turn",
          title: "Allow hive_list_files?",
          request: {
            input: { path: "." },
            tool: { id: "client.hive_list_files", definition: "PythonTool(name='hive_list_files')" },
          },
        },
      },
    });
    const view = eventView(value);
    expect(view.body).toBe('Tool: client.hive_list_files\nInput: {"path":"."}');
    expect(view.body).not.toContain("PythonTool");
  });

  it("presents tool calls and hides streaming duplicates", () => {
    const tool = event({
      event: {
        event_type: "EntryCompleted",
        entry: { name: "client.hive_run_command", arguments: { program: "cargo" } },
      },
    });
    expect(eventView(tool)).toMatchObject({ kind: "tool", title: "hive_run_command" });
    const delta = event({ event: { event_type: "TextDelta", text: "partial" } });
    expect(eventView(delta).kind).toBe("other");
  });

  it("presents idle-worker board mentions without a tool event", () => {
    const mention: EventRecord = {
      ...event({}),
      kind: "board_mention",
      payload: { author: "coord", content: "Please review" },
    };
    expect(eventView(mention)).toMatchObject({
      kind: "board",
      title: "coord mentioned you",
      body: "Please review",
    });
  });

  it("flattens SDK message content arrays", () => {
    const message = event({
      event: {
        event_type: "EntryCompleted",
        entry: {
          role: "user",
          content: [{ type: "text", text: "Inspect " }, { type: "text", text: "the repository" }],
        },
      },
    });
    expect(eventView(message)).toMatchObject({ kind: "message", body: "Inspect the repository" });
  });
});
