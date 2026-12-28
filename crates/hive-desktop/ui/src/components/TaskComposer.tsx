import { ArrowRight } from "lucide-react";
import type { ApprovalMode } from "../types";

interface TaskComposerProps {
  repo: string;
  task: string;
  model: string;
  approvalMode: ApprovalMode;
  busy: boolean;
  onRepoChange: (value: string) => void;
  onTaskChange: (value: string) => void;
  onModelChange: (value: string) => void;
  onApprovalModeChange: (value: ApprovalMode) => void;
  onSubmit: () => void;
}

export function TaskComposer({
  repo,
  task,
  model,
  approvalMode,
  busy,
  onRepoChange,
  onTaskChange,
  onModelChange,
  onApprovalModeChange,
  onSubmit,
}: TaskComposerProps) {
  return (
    <form
      className="task-composer surface"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <div className="composer-heading">
        <h2>New swarm</h2>
        <span>Studio Agents</span>
      </div>
      <label className="field">
        <span>Repository</span>
        <input
          value={repo}
          onChange={(event) => onRepoChange(event.target.value)}
          placeholder="/path/to/project"
          spellCheck={false}
          required
        />
      </label>
      <label className="field">
        <span>Task</span>
        <textarea
          value={task}
          onChange={(event) => onTaskChange(event.target.value)}
          placeholder="Implement the task tracker described in SPEC.md"
          rows={6}
          required
        />
      </label>
      <div className="form-row">
        <label className="field">
          <span>Model</span>
          <input value={model} onChange={(event) => onModelChange(event.target.value)} required />
        </label>
        <label className="field">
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
      <button className="button primary composer-submit" type="submit" disabled={busy}>
        {busy ? "Planning swarm…" : "Plan swarm"}
        <ArrowRight size={16} strokeWidth={1.5} />
      </button>
      <p className="form-note">Independent sessions, disjoint worktrees, no automatic pushes</p>
    </form>
  );
}
