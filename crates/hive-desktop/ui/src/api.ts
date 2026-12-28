import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  mockDetail,
  mockDiff,
  mockEvents,
  mockPlan,
  mockRuns,
} from "./mock";
import type {
  ApprovalMode,
  DiffReview,
  EventRecord,
  HiveEvent,
  Plan,
  PlanView,
  Run,
  RunDetail,
  VerificationRecord,
} from "./types";

const isMock = new URLSearchParams(window.location.search).has("mock");
const clone = <T,>(value: T): T => structuredClone(value);

export const api = {
  async listRuns(limit = 50): Promise<Run[]> {
    return isMock ? clone(mockRuns) : invoke("list_runs", { limit });
  },

  async getRunDetail(runId: string): Promise<RunDetail> {
    return isMock ? clone(mockDetail) : invoke("get_run_detail", { runId });
  },

  async planSwarm(
    repo: string,
    task: string,
    model: string,
    timeout = 300,
  ): Promise<PlanView> {
    if (isMock) {
      return { run_id: mockDetail.run.id, plan: clone(mockPlan) };
    }
    return invoke("plan_swarm", { repo, task, model, timeout });
  },

  async startSwarm(
    runId: string,
    plan: Plan,
    model: string,
    approvalMode: ApprovalMode,
  ): Promise<RunDetail> {
    if (isMock) {
      return clone(mockDetail);
    }
    return invoke("start_swarm", { runId, plan, model, approvalMode });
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

  async integrateVerify(
    runId: string,
    model: string,
    timeout = 600,
  ): Promise<{ passed: boolean; [key: string]: unknown }> {
    if (isMock) {
      return { passed: true, run_id: runId };
    }
    return invoke("integrate_verify", { runId, model, timeout });
  },

  async verifyRun(runId: string, timeout = 120): Promise<VerificationRecord> {
    if (isMock) {
      throw new Error("No integration is available in the preview");
    }
    return invoke("verify_run", { runId, timeout });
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
