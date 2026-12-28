import { CheckCircle2, XCircle } from "lucide-react";
import { commandText } from "../event";
import type { VerificationRecord } from "../types";

interface VerificationViewProps {
  verifications: VerificationRecord[];
  summaryPassed: boolean | null;
}

export function VerificationView({ verifications, summaryPassed }: VerificationViewProps) {
  return (
    <div className="verification-view">
      {summaryPassed !== null && (
        <div className={`verification-banner ${summaryPassed ? "passed" : "failed"}`}>
          {summaryPassed ? <CheckCircle2 size={18} /> : <XCircle size={18} />}
          <strong>{summaryPassed ? "Swarm verification passed" : "Swarm verification did not pass"}</strong>
        </div>
      )}
      {verifications.length === 0 && summaryPassed === null && (
        <div className="empty-detail">No verification has run yet</div>
      )}
      {verifications.map((record) => (
        <article className="verification-record surface" key={record.id}>
          <div className="verification-heading">
            {record.passed ? <CheckCircle2 size={18} /> : <XCircle size={18} />}
            <div>
              <h2>{record.passed ? "All checks passed" : "Checks failed"}</h2>
              <p>{new Date(record.created_at).toLocaleString()}</p>
            </div>
          </div>
          {record.results.map((result) => (
            <section className="verification-result" key={commandText(result.command)}>
              <div className="result-heading">
                <code>{commandText(result.command)}</code>
                <span className={result.exit_code === 0 ? "result-pass" : "result-fail"}>
                  exit {result.exit_code} · {(result.duration_ms / 1000).toFixed(1)}s
                </span>
              </div>
              {(result.stdout || result.stderr) && (
                <details>
                  <summary>Output</summary>
                  <pre>{result.stdout}{result.stderr}</pre>
                </details>
              )}
            </section>
          ))}
        </article>
      ))}
    </div>
  );
}
