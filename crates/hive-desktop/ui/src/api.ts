import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  mockDetail,
  mockDiff,
  mockEvents,
  mockPlan,
  mockRuns,
  mockSettings,
} from "./mock";
import type {
  ApprovalMode,
  DiffReview,
  EventRecord,
  HiveEvent,
  Plan,
  PlanView,
  Provider,
  Run,
  RunDetail,
  Settings,
  SettingsView,
  VerificationRecord,
} from "./types";

const isMock = new URLSearchParams(window.location.search).has("mock");
const clone = <T,>(value: T): T => structuredClone(value);
let currentMockSettings = clone(mockSettings);

export const api = {
  async getSettings(): Promise<SettingsView> {
    return isMock ? clone(currentMockSettings) : invoke("get_settings");
  },

  async saveSettings(settings: Settings): Promise<SettingsView> {
    if (isMock) {
      currentMockSettings = { ...currentMockSettings, ...clone(settings) };
      return clone(currentMockSettings);
    }
    return invoke("save_settings", { settings });
  },

  async saveToken(provider: Provider, token: string, sessionOnly: boolean): Promise<SettingsView> {
    if (isMock) {
      currentMockSettings = {
        ...currentMockSettings,
        provider,
        has_token: true,
        token_source: sessionOnly ? "session" : "vault",
      };
      return clone(currentMockSettings);
    }
    return invoke("save_token", { provider, token, sessionOnly });
  },

  async clearToken(provider: Provider): Promise<SettingsView> {
    if (isMock) {
      currentMockSettings = {
        ...currentMockSettings,
        provider,
        has_token: false,
        token_source: "none",
      };
      return clone(currentMockSettings);
    }
    return invoke("clear_token", { provider });
  },

  async listRuns(limit = 50): Promise<Run[]> {
    return isMock ? clone(mockRuns) : invoke("list_runs", { limit });
  },

  async getRunDetail(runId: string): Promise<RunDetail> {
    return isMock ? clone(mockDetail) : invoke("get_run_detail", { runId });
  },

  async planSwarm(repo: string, task: string): Promise<PlanView> {
    if (isMock) {
      return { run_id: mockDetail.run.id, plan: clone(mockPlan) };
    }
    return invoke("plan_swarm", { repo, task });
  },

  async startSwarm(
    runId: string,
    plan: Plan,
    approvalMode: ApprovalMode,
  ): Promise<RunDetail> {
    if (isMock) {
      return clone(mockDetail);
    }
    return invoke("start_swarm", { runId, plan, approvalMode });
  },

  async messageWorker(runId: string, workerId: string, content: string): Promise<void> {
    if (!isMock) {
      return invoke("message_worker", { runId, workerId, content });
    }
  },

  async interruptWorker(runId: string, workerId: string): Promise<void> {
    if (!isMock) {
      return invoke("interrupt_worker", { runId, workerId });
    }
  },

  async closeWorker(runId: string, workerId: string): Promise<void> {
    if (!isMock) {
      return invoke("close_worker", { runId, workerId });
    }
  },

  async closeRun(runId: string): Promise<void> {
    if (!isMock) {
      return invoke("close_run", { runId });
    }
  },

  async answerWorker(
    runId: string,
    workerId: string,
    turnId: string,
    callbackId: string,
    allow: boolean,
    reason?: string,
  ): Promise<void> {
    if (!isMock) {
      return invoke("answer_worker", {
        runId,
        workerId,
        turnId,
        callbackId,
        allow,
        reason,
      });
    }
  },

  async integrateVerify(runId: string): Promise<{ passed: boolean; [key: string]: unknown }> {
    if (isMock) {
      return { passed: true, run_id: runId };
    }
    return invoke("integrate_verify", { runId });
  },

  async verifyRun(runId: string): Promise<VerificationRecord> {
    if (isMock) {
      throw new Error("No integration is available in the preview");
    }
    return invoke("verify_run", { runId });
  },

  async getWorkerEvents(workerId: string, limit = 200): Promise<EventRecord[]> {
    if (isMock) {
      return clone(mockEvents.filter((event) => event.worker_id === workerId).slice(-limit));
    }
    return invoke("get_worker_events", { workerId, limit });
  },

  async getDiffReview(runId: string): Promise<DiffReview> {
    return isMock ? clone(mockDiff) : invoke("get_diff_review", { runId });
  },

  async onEvent(callback: (event: HiveEvent) => void): Promise<() => void> {
    if (isMock) {
      return () => undefined;
    }
    return listen<HiveEvent>("hive://event", (event) => callback(event.payload));
  },
};
