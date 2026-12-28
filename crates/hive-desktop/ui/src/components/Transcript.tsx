import { Check, X } from "lucide-react";
import { eventView, formatTime } from "../event";
import type { Approval, EventRecord } from "../types";

interface TranscriptProps {
  events: EventRecord[];
  onAnswer: (approval: Approval, allow: boolean) => void;
  busy: boolean;
}

export function Transcript({ events, onAnswer, busy }: TranscriptProps) {
  if (events.length === 0) {
    return <div className="empty-detail">No events yet</div>;
  }
  return (
    <div className="transcript-list">
      {events.map((event) => {
        const view = eventView(event);
        if (view.kind === "other") {
          return null;
        }
        return (
          <article className={`event event-${view.kind}`} key={event.id}>
            <div className="event-meta">
              <strong>{view.title}</strong>
              <time>{formatTime(event.created_at)}</time>
            </div>
            {view.body && <p>{view.body}</p>}
            {view.approval && (
              <div className="button-row approval-actions">
                <button
                  className="button primary small"
                  type="button"
                  onClick={() => onAnswer(view.approval!, true)}
                  disabled={busy}
                >
                  <Check size={14} strokeWidth={1.5} />
                  Allow
                </button>
                <button
                  className="button secondary small"
                  type="button"
                  onClick={() => onAnswer(view.approval!, false)}
                  disabled={busy}
                >
                  <X size={14} strokeWidth={1.5} />
                  Deny
                </button>
              </div>
            )}
          </article>
        );
      })}
    </div>
  );
}
