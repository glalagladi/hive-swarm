import { Check, X } from "lucide-react";
import { commandText } from "../event";
import type { ApprovalMode, Plan } from "../types";

interface PlanReviewProps {
  plan: Plan;
  model: string;
  approvalMode: ApprovalMode;
  busy: boolean;
  onModelChange: (value: string) => void;
  onApprovalModeChange: (value: ApprovalMode) => void;
  onStart: () => void;
  onReject: () => void;
}

export function PlanReview({
  plan,
  model,
  approvalMode,
  busy,
  onModelChange,
  onApprovalModeChange,
  onStart,
  onReject,
}: PlanReviewProps) {
  return (
    <div className="plan-review">
      <header className="plan-header">
        <p className="section-kicker">Plan review</p>
        <h1>Check the work before the swarm starts</h1>
        <p>{plan.task}</p>
      </header>
      <div className="plan-workers">
        {plan.workers.map((worker) => (
          <article className="plan-worker surface" key={worker.name}>
            <div className="plan-worker-heading">
              <div>
                <h2>{worker.name}</h2>
                <p>{worker.role}</p>
              </div>
              <code>{worker.ownership.join(", ")}</code>
            </div>
            <p>{worker.objective}</p>
            <div className="plan-done">
              <span>Done when</span>
              <p>{worker.done_criteria}</p>
            </div>
            <div className="command-list">
              {worker.allowed_commands.map((command) => (
                <code key={commandText(command)}>{commandText(command)}</code>
              ))}
            </div>
          </article>
        ))}
      </div>
      <section className="plan-verification surface">
        <h2>Final verification</h2>
        <div className="command-list">
          {plan.verification_commands.map((command) => (
            <code key={commandText(command)}>{commandText(command)}</code>
          ))}
        </div>
      </section>
      <footer className="plan-actions surface">
        <div className="plan-settings">
          <label className="field compact">
            <span>Model</span>
            <input value={model} onChange={(event) => onModelChange(event.target.value)} />
          </label>
          <label className="field compact">
            <span>Tool approvals</span>
            <select
              value={approvalMode}
              onChange={(event) => onApprovalModeChange(event.target.value as ApprovalMode)}
            >
              <option value="ask">Ask each time</option>
              <option value="auto">Automatic for trusted repos</option>
            </select>
          </label>
        </div>
        <div className="button-row">
          <button className="button secondary" type="button" onClick={onReject} disabled={busy}>
            <X size={16} strokeWidth={1.5} />
            Reject
          </button>
          <button className="button primary" type="button" onClick={onStart} disabled={busy}>
            <Check size={16} strokeWidth={1.5} />
            {busy ? "Starting…" : "Start swarm"}
          </button>
        </div>
      </footer>
    </div>
  );
}
