import { useEffect, useState, type ReactNode } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { getHistory } from "../../services/ipc";
import { isAppError, type AppError, type HistorySnapshot } from "../../types/ipc";

export function HistoryPage() {
  const [history, setHistory] = useState<HistorySnapshot | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  useEffect(() => {
    let cancelled = false;
    getHistory()
      .then((value) => {
        if (!cancelled) {
          setHistory(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled && isAppError(reason)) {
          setError(reason);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const empty =
    history !== null &&
    history.sessions.length === 0 &&
    history.detections.length === 0 &&
    history.cleanups.length === 0 &&
    history.quarantines.length === 0;

  return (
    <>
      <PageHeader
        title="History"
        description="Scan, detection, cleanup, and quarantine history is read from the local database, within the saved retention limits."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      {history ? (
        <>
          <p className="muted">
            Session limit {history.limits.sessionLimit}. Maximum age {history.limits.maxAgeDays}{" "}
            days.
          </p>
          <ul className="note-list">
            {history.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {empty ? (
            <EmptyState detail="The local database has no scan, detection, cleanup, or quarantine records in the current retention window. An empty database is not displayed as a completed scan." />
          ) : (
            <>
              <HistorySection title="Scans">
                {history.sessions.length === 0 ? (
                  <p className="muted">No stored scan sessions are in this window.</p>
                ) : (
                  <ul className="note-list">
                    {history.sessions.map((session) => (
                      <li key={session.id}>
                        {session.kind} {session.status}: {session.filesChecked} checked,{" "}
                        {session.filesSkipped} skipped, started {session.startedAt}
                        {session.errorMessage ? `. ${session.errorMessage}` : ""}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title="Detections">
                {history.detections.length === 0 ? (
                  <p className="muted">No stored detections are in this window.</p>
                ) : (
                  <ul className="note-list">
                    {history.detections.map((detection) => (
                      <li key={detection.id}>
                        {detection.wording} {detection.path}. Severity {detection.severity},
                        confidence {detection.confidence}.
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title="Cleanup">
                {history.cleanups.length === 0 ? (
                  <p className="muted">No stored cleanup records are in this window.</p>
                ) : (
                  <ul className="note-list">
                    {history.cleanups.map((cleanup) => (
                      <li key={cleanup.id}>
                        {cleanup.category} {cleanup.status}, started {cleanup.startedAt}
                        {cleanup.filesDeleted === null
                          ? ""
                          : `, deleted ${cleanup.filesDeleted}`}
                        {cleanup.bytesFreed === null ? "" : `, ${cleanup.bytesFreed} bytes`}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title="Quarantine">
                {history.quarantines.length === 0 ? (
                  <p className="muted">No stored quarantine records are in this window.</p>
                ) : (
                  <ul className="note-list">
                    {history.quarantines.map((item) => (
                      <li key={item.id}>
                        {item.originalPath} — {item.reason}. Status {item.status}. Time{" "}
                        {item.quarantinedAt}.
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
            </>
          )}
        </>
      ) : error ? null : (
        <EmptyState detail="History has not been loaded. No sample sessions are shown." />
      )}
    </>
  );
}

function HistorySection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="panel" style={{ marginTop: 16 }}>
      <h2>{title}</h2>
      {children}
    </section>
  );
}
