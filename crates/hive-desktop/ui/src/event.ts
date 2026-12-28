import type { Approval, CommandSpec, EventRecord } from "./types";

export interface EventView {
  kind: "message" | "tool" | "status" | "approval" | "error" | "board" | "other";
  title: string;
  body?: string;
  approval?: Approval;
}

export function commandText(command: CommandSpec): string {
  return [command.program, ...command.args].join(" ");
}

export function formatTime(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "";
  }
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(date);
}

export function shortText(value: unknown, limit = 240): string {
  const text = typeof value === "string" ? value : JSON.stringify(value);
  if (!text) {
    return "";
  }
  return text.length > limit ? `${text.slice(0, limit)}…` : text;
}

export function approvalFromEvent(event: EventRecord): Approval | null {
  if (event.kind !== "agent_event") {
    return null;
  }
  const data = event.payload?.event;
  if (data?.event_type !== "CallbackOpened") {
    return null;
  }
  const callback = data.callback;
  if (!callback?.id || !callback?.turn_id) {
    return null;
  }
  return {
    id: callback.id,
    turn_id: callback.turn_id,
    title: callback.title ?? "Approval required",
    request: callback.request,
  };
}

function messageText(entry: { text?: unknown; content?: unknown }): unknown {
  if (typeof entry.text === "string") {
    return entry.text;
  }
  if (Array.isArray(entry.content)) {
    return entry.content.map((part) => {
      if (typeof part === "string") {
        return part;
      }
      return part && typeof part === "object" && "text" in part ? String(part.text) : "";
    }).join("");
  }
  return entry.content;
}

function approvalText(request: unknown): string {
  if (!request || typeof request !== "object" || Array.isArray(request)) {
    return shortText(request, 500);
  }
  const value = request as { input?: unknown; tool?: { id?: unknown; name?: unknown } };
  const toolValue = value.tool;
  const tool = toolValue && typeof toolValue === "object"
    ? String(toolValue.id ?? toolValue.name ?? "")
    : "";
  const input = "input" in value ? value.input : request;
  return shortText(`${tool ? `Tool: ${tool}\n` : ""}Input: ${shortText(input, 360)}`, 500);
}

export function eventView(event: EventRecord): EventView {
  if (event.kind === "turn_finished") {
    const outcome = event.payload?.outcome ?? "Finished";
    const state = event.payload?.state;
    return {
      kind: outcome === "Failed" ? "error" : "status",
      title: `Turn ${String(outcome).toLowerCase()}`,
      body: shortText(state?.text ?? state?.output ?? state?.error ?? "", 500),
    };
  }
  if (event.kind === "error") {
    return {
      kind: "error",
      title: "Agent error",
      body: shortText(event.payload?.message ?? event.payload, 500),
    };
  }
  if (event.kind === "board_post" || event.kind === "board_mention") {
    return {
      kind: "board",
      title: event.kind === "board_mention"
        ? `${event.payload?.author ?? "worker"} mentioned you`
        : `${event.payload?.author ?? "worker"} posted to the board`,
      body: shortText(event.payload?.content, 500),
    };
  }
  if (event.kind !== "agent_event") {
    return { kind: "other", title: event.kind.replaceAll("_", " ") };
  }

  const data = event.payload?.event;
  const eventType = data?.event_type ?? "Event";
  if (eventType === "CallbackOpened") {
    const approval = approvalFromEvent(event);
    return {
      kind: "approval",
      title: approval?.title ?? "Approval required",
      body: approvalText(approval?.request),
      approval: approval ?? undefined,
    };
  }
  if (eventType === "TurnStarted") {
    return { kind: "status", title: "Turn started" };
  }
  if (eventType === "CallbackResolved") {
    return { kind: "status", title: "Approval resolved" };
  }
  if (eventType === "EntryCompleted") {
    const entry = data.entry ?? data.value?.entry ?? {};
    if (entry.name) {
      return {
        kind: "tool",
        title: entry.name.replace("client.", ""),
        body: shortText(entry.arguments ?? entry.input, 500),
      };
    }
    if (entry.role) {
      return {
        kind: "message",
        title: entry.role === "user" ? "You" : "Agent",
        body: shortText(messageText(entry), 1000),
      };
    }
  }
  if (eventType === "TextDelta" || eventType === "TurnEnded") {
    return { kind: "other", title: eventType };
  }
  return { kind: "other", title: eventType };
}
