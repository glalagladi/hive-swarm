import { useCallback, useEffect, useMemo, useState } from "react";
import {
  FlaskConical,
  GitBranch,
  MessageSquare,
  Pause,
  Play,
  Plus,
  RefreshCw,
  ScrollText,
  Send,
  Settings2,
  Square,
  X,
} from "lucide-react";
import { api } from "./api";
import { appearanceTheme, providerLabel } from "./appearance";
import { CombCell } from "./components/CombCell";
import { HighlandMascot, HighlandMark } from "./components/HighlandMascot";
import { PlanReview } from "./components/PlanReview";
import { SettingsPanel } from "./components/SettingsPanel";
import { TaskComposer } from "./components/TaskComposer";
import { Transcript } from "./components/Transcript";
import { VerificationView } from "./components/VerificationView";
import { formatTime, shortText } from "./event";
import type {
  Approval,
  ApprovalMode,
  DiffReview,
  EventRecord,
  Plan,
  Provider,
  Run,
  RunDetail,
  Settings,
  SettingsView,
} from "./types";

type Tab = "board" | "transcript" | "diff" | "tests";

const searchParams = new URLSearchParams(window.location.search);
const previewRunId = searchParams.get("run");
const isMockPreview = searchParams.has("mock");

export default function App() {
  const [runs, setRuns] = useState<Run[]>([]);
  const [detail, setDetail] = useState<RunDetail | null>(null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [planRunId, setPlanRunId] = useState<string | null>(null);
  const [reviewingPlan, setReviewingPlan] = useState(false);
  const [selectedWorkerId, setSelectedWorkerId] = useState<string | null>(null);
  const [events, setEvents] = useState<EventRecord[]>([]);
  const [view, setView] = useState<Tab>("board");
  const [repo, setRepo] = useState("");
  const [task, setTask] = useState("");
  const [model, setModel] = useState("mistral-large-latest");
  const [approvalMode, setApprovalMode] = useState<ApprovalMode>("ask");
  const [message, setMessage] = useState("");
  const [diff, setDiff] = useState<DiffReview | null>(null);
  const [verificationSummary, setVerificationSummary] = useState<boolean | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [settingsView, setSettingsView] = useState<SettingsView | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const activeRunId = detail?.run.id ?? planRunId;
  const selectedWorker = detail?.workers.find((worker) => worker.id === selectedWorkerId) ?? null;
  const mode = reviewingPlan && plan ? "plan" : detail ? "run" : "compose";
  const provider = settingsView?.provider ?? "mistral";

  const refreshRuns = useCallback(async () => {
    setRuns(await api.listRuns());
  }, []);

  const refreshDetail = useCallback(async (runId: string) => {
    const next = await api.getRunDetail(runId);
    setDetail(next);
    setSelectedWorkerId((current) => {
      if (current && next.workers.some((worker) => worker.id === current)) {
        return current;
      }
      return next.workers.find((worker) => worker.role === "worker")?.id ?? next.workers[0]?.id ?? null;
    });
    return next;
  }, []);

  const refreshEvents = useCallback(async (workerId: string) => {
    setEvents(await api.getWorkerEvents(workerId));
  }, []);

  const openRun = useCallback(
    async (runId: string) => {
      setBusy("load");
      setError(null);
      try {
        const next = await refreshDetail(runId);
        const worker = next.workers.find((item) => item.role === "worker") ?? next.workers[0];
        setPlanRunId(runId);
        setPlan(null);
        setReviewingPlan(false);
        setVerificationSummary(null);
        setDiff(null);
        setView("board");
        if (worker) {
          setSelectedWorkerId(worker.id);
          await refreshEvents(worker.id);
        } else {
          setEvents([]);
        }
      } catch (cause) {
        setError(String(cause));
      } finally {
        setBusy(null);
      }
    },
    [refreshDetail, refreshEvents],
  );

  useEffect(() => {
    void api.getSettings().then((next) => {
      setSettingsView(next);
      setModel(next.model);
      setApprovalMode(next.approval_mode);
      setRepo((current) => current || next.repository);
    }).catch((cause) => setError(String(cause)));
  }, []);

  useEffect(() => {
    if (!settingsView) {
      return;
    }
    const theme = appearanceTheme(settingsView);
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme.includes("dark") || theme.includes("night") || theme.includes("mocha") ? "dark" : "light";
  }, [settingsView]);

  useEffect(() => {
    void api
      .listRuns()
      .then(async (items) => {
        setRuns(items);
        const requestedRun = items.find((item) => item.id === previewRunId)
          ?? (isMockPreview && previewRunId === "demo" ? items[0] : undefined);
        if (requestedRun) {
          await openRun(requestedRun.id);
        }
      })
      .catch((cause) => setError(String(cause)));
  }, [openRun]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    if (!activeRunId) {
      return;
    }
    void api.onEvent((event) => {
      if (event.run_id !== activeRunId) {
        return;
      }
      void refreshDetail(activeRunId).catch((cause) => setError(String(cause)));
      if (event.worker_id === selectedWorkerId) {
        void refreshEvents(event.worker_id).catch((cause) => setError(String(cause)));
      }
    }).then((cleanup) => {
      if (cancelled) {
        cleanup();
      } else {
        unlisten = cleanup;
      }
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [activeRunId, selectedWorkerId, refreshDetail, refreshEvents]);

  useEffect(() => {
    let cancelled = false;
    if (!selectedWorkerId) {
      setEvents([]);
      return;
    }
    void api.getWorkerEvents(selectedWorkerId).then((items) => {
      if (!cancelled) {
        setEvents(items);
      }
    }).catch((cause) => setError(String(cause)));
    return () => {
      cancelled = true;
    };
  }, [selectedWorkerId]);

  useEffect(() => {
    if (!activeRunId) {
      return;
    }
    const timer = window.setInterval(() => {
      void refreshDetail(activeRunId).catch(() => undefined);
      if (selectedWorkerId) {
        void refreshEvents(selectedWorkerId).catch(() => undefined);
      }
    }, 2000);
    return () => window.clearInterval(timer);
  }, [activeRunId, selectedWorkerId, refreshDetail, refreshEvents]);

  async function perform(key: string, action: () => Promise<void>): Promise<boolean> {
    setBusy(key);
    setError(null);
    try {
      await action();
      return true;
    } catch (cause) {
      setError(String(cause));
      return false;
    } finally {
      setBusy(null);
    }
  }

  async function handleSaveSettings(settings: Settings): Promise<boolean> {
    return perform("settings", async () => {
      const next = await api.saveSettings(settings);
      setSettingsView(next);
      setApprovalMode(next.approval_mode);
      if (!planRunId) {
        setModel(next.model);
        setRepo(next.repository);
      }
    });
  }

  async function handleSaveToken(provider: Provider, token: string, sessionOnly: boolean): Promise<boolean> {
    return perform("token", async () => {
      setSettingsView(await api.saveToken(provider, token, sessionOnly));
    });
  }

  async function handleClearToken(provider: Provider): Promise<boolean> {
    return perform("token", async () => {
      setSettingsView(await api.clearToken(provider));
    });
  }

  async function handlePlan() {
    await perform("plan", async () => {
      const result = await api.planSwarm(repo, task);
      setPlan(result.plan);
      setPlanRunId(result.run_id);
      setReviewingPlan(true);
      await refreshDetail(result.run_id);
      await refreshRuns();
    });
  }

  async function handleStart() {
    if (!plan || !planRunId) {
      return;
    }
    await perform("start", async () => {
      const next = await api.startSwarm(planRunId, plan, approvalMode);
      setDetail(next);
      setReviewingPlan(false);
      setPlan(null);
      const worker = next.workers.find((item) => item.role === "worker") ?? next.workers[0];
      if (worker) {
        setSelectedWorkerId(worker.id);
        await refreshEvents(worker.id);
      }
      await refreshRuns();
    });
  }

  function resetComposer() {
    setDetail(null);
    setPlan(null);
    setPlanRunId(null);
    setReviewingPlan(false);
    setSelectedWorkerId(null);
    setEvents([]);
    setDiff(null);
    setVerificationSummary(null);
    setView("board");
    setError(null);
    setRepo(settingsView?.repository ?? "");
    setModel(settingsView?.model ?? "mistral-large-latest");
    setApprovalMode(settingsView?.approval_mode ?? "ask");
  }

  async function handleReject() {
    if (!planRunId) {
      resetComposer();
      return;
    }
    await perform("reject", async () => {
      await api.closeRun(planRunId);
      resetComposer();
      await refreshRuns();
    });
  }

  async function handleMessage() {
    if (!activeRunId || !selectedWorker || !message.trim()) {
      return;
    }
    const content = message;
    await perform("message", async () => {
      await api.messageWorker(activeRunId, selectedWorker.id, content);
      setMessage("");
      await refreshEvents(selectedWorker.id);
    });
  }

  async function handleInterrupt() {
    if (!activeRunId || !selectedWorker) {
      return;
    }
    await perform("interrupt", async () => {
      await api.interruptWorker(activeRunId, selectedWorker.id);
      await refreshDetail(activeRunId);
    });
  }

  async function handleCloseWorker() {
    if (!activeRunId || !selectedWorker) {
      return;
    }
    if (!window.confirm(`Close ${selectedWorker.name}? Its transcript and unmerged work will be preserved.`)) {
      return;
    }
    await perform("close", async () => {
      await api.closeWorker(activeRunId, selectedWorker.id);
      await refreshDetail(activeRunId);
    });
  }

  async function handleCloseRun() {
    if (!activeRunId || !window.confirm("Close every agent in this run? Saved history and worktrees will be preserved.")) {
      return;
    }
    await perform("close-run", async () => {
      await api.closeRun(activeRunId);
      await refreshDetail(activeRunId);
      await refreshRuns();
    });
  }

  async function handleAnswer(approval: Approval, allow: boolean) {
    if (!activeRunId || !selectedWorker) {
      return;
    }
    await perform("answer", async () => {
      await api.answerWorker(
        activeRunId,
        selectedWorker.id,
        approval.turn_id,
        approval.id,
        allow,
        allow ? undefined : "Denied in Cattle Swarm",
      );
      await refreshEvents(selectedWorker.id);
      await refreshDetail(activeRunId);
    });
  }

  async function handleIntegrate() {
    if (!activeRunId) {
      return;
    }
    await perform("integrate", async () => {
      const summary = await api.integrateVerify(activeRunId);
      setVerificationSummary(summary.passed);
      await refreshDetail(activeRunId);
      setDiff(await api.getDiffReview(activeRunId));
      setView("tests");
      if (!summary.passed) {
        setError("Verification did not pass. Inspect the verifier report and command output.");
      }
    });
  }

  async function handleLoadDiff() {
    if (!activeRunId) {
      return;
    }
    await perform("diff", async () => {
      setDiff(await api.getDiffReview(activeRunId));
    });
  }

  const workerCells = useMemo(
    () =>
      detail?.workers.map((worker) => (
        <CombCell
          key={worker.id}
          worker={worker}
          selected={worker.id === selectedWorkerId}
          onSelect={(selected) => setSelectedWorkerId(selected.id)}
        />
      )) ?? [],
    [detail, selectedWorkerId],
  );

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <HighlandMark />
          <span>Cattle Swarm</span>
        </div>
        <div className="sidebar-actions">
          <button className="button new-task" type="button" onClick={resetComposer}>
            <Plus size={16} strokeWidth={1.5} />
            New task
          </button>
          <button className="button new-task" type="button" onClick={() => { setError(null); setSettingsOpen(true); }}>
            <Settings2 size={16} strokeWidth={1.5} />
            Settings
          </button>
        </div>
        <nav className="run-nav" aria-label="Runs">
          <div className="nav-label">Runs</div>
          <div className="run-list">
            {runs.map((run) => (
              <button
                type="button"
                className={`run-item${run.id === activeRunId ? " active" : ""}`}
                key={run.id}
                title={run.task}
                onClick={() => void openRun(run.id)}
              >
                <span>{shortText(run.task, 54)}</span>
                <small>{run.status.replaceAll("_", " ")}</small>
              </button>
            ))}
            {runs.length === 0 && <p className="nav-empty">No runs yet</p>}
          </div>
        </nav>
        <div className="sidebar-footer">
          <span className="runtime-status"><span className="status-dot" />{providerLabel(provider)}</span>
          <p>Local supervisor · no automatic pushes</p>
        </div>
      </aside>

      <main className={`main mode-${mode}`} aria-busy={busy !== null}>
        {error && (
          <div className="error-banner" role="alert">
            <span>{error}</span>
            <button type="button" onClick={() => setError(null)} aria-label="Dismiss error">
              <X size={16} />
            </button>
          </div>
        )}

        {mode === "compose" && (
          <div className="compose-hero">
            <section className="hero-copy">
              <p className="section-kicker">Local-first agent swarm</p>
              <h1>Give your swarm a clear task</h1>
              <p className="hero-description">
                Split independent work, keep every worker visible, and verify the integrated result before you review the diff.
              </p>
              <HighlandMascot className="highland-mascot" />
            </section>
            <TaskComposer
              repo={repo}
              task={task}
              model={model}
              provider={provider}
              approvalMode={approvalMode}
              busy={busy === "plan"}
              onRepoChange={setRepo}
              onTaskChange={setTask}
              onApprovalModeChange={setApprovalMode}
              onSubmit={() => void handlePlan()}
            />
          </div>
        )}

        {mode === "plan" && plan && (
          <PlanReview
            plan={plan}
            model={model}
            approvalMode={approvalMode}
            busy={busy !== null}
            onApprovalModeChange={setApprovalMode}
            onStart={() => void handleStart()}
            onReject={() => void handleReject()}
          />
        )}

        {mode === "run" && detail && (
          <div className="run-view">
            <header className="run-header">
              <div className="run-title">
                <p className="section-kicker">Run {detail.run.id.slice(0, 8)} · {detail.run.status.replaceAll("_", " ")}</p>
                <h1 title={detail.run.task}>{shortText(detail.run.task, 160)}</h1>
                <p>{detail.run.repository}</p>
              </div>
              <div className="button-row run-actions">
                <button className="button secondary" type="button" onClick={() => void handleCloseRun()} disabled={busy !== null}>
                  <Square size={15} strokeWidth={1.5} />
                  Close swarm
                </button>
                <button
                  className="button primary"
                  type="button"
                  onClick={() => void handleIntegrate()}
                  disabled={busy !== null || !detail.workers.some((worker) => worker.role === "worker")}
                >
                  <Play size={15} strokeWidth={1.5} />
                  {busy === "integrate" ? "Verifying…" : "Integrate & verify"}
                </button>
              </div>
            </header>

            <div className="run-layout">
              <section className="workspace-panel surface">
                <div className="tabs" role="tablist" aria-label="Run details">
                  <button type="button" role="tab" aria-selected={view === "board"} className={view === "board" ? "active" : ""} onClick={() => setView("board")}>
                    <MessageSquare size={15} strokeWidth={1.5} />Board
                  </button>
                  <button type="button" role="tab" aria-selected={view === "transcript"} className={view === "transcript" ? "active" : ""} onClick={() => setView("transcript")}>
                    <ScrollText size={15} strokeWidth={1.5} />Transcript
                  </button>
                  <button type="button" role="tab" aria-selected={view === "diff"} className={view === "diff" ? "active" : ""} onClick={() => setView("diff")}>
                    <GitBranch size={15} strokeWidth={1.5} />Diff
                  </button>
                  <button type="button" role="tab" aria-selected={view === "tests"} className={view === "tests" ? "active" : ""} onClick={() => setView("tests")}>
                    <FlaskConical size={15} strokeWidth={1.5} />Tests
                  </button>
                </div>

                <div className="tab-content">
                  {view === "board" && (
                    <div className="board-view">
                      <section className="comb-section">
                        <div className="section-heading">
                          <h2>Swarm</h2>
                          <span>{detail.workers.filter((worker) => ["running", "spawning", "waiting"].includes(worker.status)).length} active · {detail.workers.length} agents</span>
                        </div>
                        <div className="comb-grid">{workerCells}</div>
                      </section>
                      <section className="board-section">
                        <div className="section-heading">
                          <h2>Shared board</h2>
                          <span>{detail.board.length} posts</span>
                        </div>
                        <div className="board-feed">
                          {detail.board.map((post) => (
                            <article className="board-post" key={post.id}>
                              <div className="event-meta">
                                <button type="button" className="author-button" onClick={() => setSelectedWorkerId(post.author_id)}>{post.author}</button>
                                <time>{formatTime(post.created_at)}</time>
                              </div>
                              <p>{post.content}</p>
                              {post.mentions.length > 0 && <span className="mentions">To {post.mentions.map((mention) => `@${mention}`).join(" ")}</span>}
                            </article>
                          ))}
                          {detail.board.length === 0 && <div className="empty-detail">Board posts will appear here</div>}
                        </div>
                      </section>
                    </div>
                  )}

                  {view === "transcript" && (
                    <Transcript events={events} onAnswer={(approval, allow) => void handleAnswer(approval, allow)} busy={busy !== null} />
                  )}

                  {view === "diff" && (
                    <div className="diff-view">
                      {diff ? (
                        <>
                          <div className="diff-meta">
                            <span>Base <code>{diff.base_commit.slice(0, 8)}</code></span>
                            <button className="button secondary small" type="button" onClick={() => void handleLoadDiff()} disabled={busy !== null}>
                              <RefreshCw size={14} strokeWidth={1.5} />Refresh
                            </button>
                          </div>
                          <pre className="diff-stat">{diff.stat}</pre>
                          <pre className="diff-code" tabIndex={0} aria-label="Integrated diff">{diff.diff || "No tracked changes"}</pre>
                          {diff.status && <pre className="diff-status">{diff.status}</pre>}
                        </>
                      ) : (
                        <div className="empty-detail">
                          <p>Integrate the run to review its base-to-result diff</p>
                          <button className="button secondary" type="button" onClick={() => void handleLoadDiff()} disabled={busy !== null}>Load diff</button>
                        </div>
                      )}
                    </div>
                  )}

                  {view === "tests" && (
                    <VerificationView verifications={detail.verifications} summaryPassed={verificationSummary} />
                  )}
                </div>
              </section>

              <aside className="inspector surface">
                {selectedWorker ? (
                  <>
                    <div className="inspector-heading">
                      <div>
                        <h2>{selectedWorker.name}</h2>
                        <p>{selectedWorker.role} · {selectedWorker.status}</p>
                      </div>
                      <span className={`status-dot status-${selectedWorker.status}`} />
                    </div>
                    <div className="button-row inspector-actions">
                      <button className="button secondary small" type="button" onClick={() => void handleInterrupt()} disabled={busy !== null || !["running", "waiting", "spawning"].includes(selectedWorker.status)}>
                        <Pause size={14} strokeWidth={1.5} />Interrupt
                      </button>
                      <button className="button secondary small danger" type="button" onClick={() => void handleCloseWorker()} disabled={busy !== null || ["closed", "closing"].includes(selectedWorker.status)}>
                        <Square size={14} strokeWidth={1.5} />Close
                      </button>
                    </div>
                    <dl className="inspector-meta">
                      <div><dt>Session</dt><dd title={selectedWorker.session_id ?? undefined}>{selectedWorker.session_id ? selectedWorker.session_id.slice(0, 8) : "Starting"}</dd></div>
                      <div><dt>Branch</dt><dd title={selectedWorker.branch ?? "Current workspace"}>{selectedWorker.branch ?? "Current workspace"}</dd></div>
                      <div><dt>Workspace</dt><dd title={selectedWorker.workspace}>{shortText(selectedWorker.workspace, 32)}</dd></div>
                    </dl>
                    <form
                      className="message-form"
                      onSubmit={(event) => {
                        event.preventDefault();
                        void handleMessage();
                      }}
                    >
                      <label htmlFor="worker-message">Message {selectedWorker.name}</label>
                      <textarea
                        id="worker-message"
                        value={message}
                        onChange={(event) => setMessage(event.target.value)}
                        placeholder="Steer this worker…"
                        rows={4}
                        disabled={["closed", "closing", "failed"].includes(selectedWorker.status)}
                      />
                      <button className="button primary" type="submit" disabled={busy !== null || !message.trim() || ["closed", "closing", "failed"].includes(selectedWorker.status)}>
                        <Send size={15} strokeWidth={1.5} />
                        {busy === "message" ? "Sending…" : "Send message"}
                      </button>
                    </form>
                    <p className="inspector-note">Closing preserves the transcript and unmerged work</p>
                  </>
                ) : (
                  <div className="empty-detail">Select a worker to inspect it</div>
                )}
              </aside>
            </div>
          </div>
        )}
      </main>

      {settingsOpen && settingsView && (
        <SettingsPanel
          initial={settingsView}
          busy={busy !== null}
          error={error}
          onClose={() => setSettingsOpen(false)}
          onSave={handleSaveSettings}
          onSaveToken={handleSaveToken}
          onClearToken={handleClearToken}
        />
      )}
    </div>
  );
}
