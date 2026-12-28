import type { CSSProperties } from "react";
import type { Worker, WorkerStatus } from "../types";

const statusColors: Record<WorkerStatus, string> = {
  spawning: "var(--accent)",
  running: "var(--accent)",
  waiting: "var(--blue)",
  idle: "var(--green)",
  closing: "var(--muted)",
  closed: "var(--muted)",
  failed: "var(--red)",
};

interface CombCellProps {
  worker: Worker;
  selected: boolean;
  onSelect: (worker: Worker) => void;
}

export function CombCell({ worker, selected, onSelect }: CombCellProps) {
  const style = {
    "--status-color": statusColors[worker.status],
  } as CSSProperties;
  return (
    <button
      type="button"
      className={`comb-cell${selected ? " selected" : ""}`}
      style={style}
      onClick={() => onSelect(worker)}
      title={`${worker.name} · ${worker.status}`}
      aria-pressed={selected}
    >
      <svg className="comb-shape" viewBox="0 0 120 104" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
        <polygon
          points="30,2 90,2 118,52 90,102 30,102 2,52"
          fill={selected ? "var(--comb-selected)" : "var(--surface)"}
          stroke={selected ? "var(--accent)" : "var(--border-strong)"}
          strokeWidth={selected ? 2 : 1}
          strokeLinejoin="round"
        />
      </svg>
      <span className="comb-content">
        <span className="comb-status-dot" />
        <strong>{worker.name}</strong>
        <span className="comb-role">{worker.role}</span>
        <span className="comb-status">{worker.status}</span>
      </span>
    </button>
  );
}
