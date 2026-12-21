import { useEffect, useState, type ReactNode } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import { getHistory } from "../../services/ipc";
import { isAppError, type AppError, type HistorySnapshot } from "../../types/ipc";

export function HistoryPage() {
  const { messages, t } = useLocale();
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
        title={messages.history.title}
        description={messages.history.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      {history ? (
        <>
          <p className="muted">
            {t(messages.history.limitsLine, {
              sessions: history.limits.sessionLimit,
              days: history.limits.maxAgeDays,
            })}
          </p>
          <ul className="note-list">
            {history.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {empty ? (
            <EmptyState detail={messages.history.emptyDetail} />
          ) : (
            <>
              <HistorySection title={messages.history.scans}>
                {history.sessions.length === 0 ? (
                  <p className="muted">{messages.history.noScans}</p>
                ) : (
                  <ul className="note-list">
                    {history.sessions.map((session) => (
                      <li key={session.id}>
                        {t(messages.history.scanLine, {
                          kind: session.kind,
                          status: session.status,
                          checked: session.filesChecked,
                          skipped: session.filesSkipped,
                          started: session.startedAt,
                          error: session.errorMessage ? `. ${session.errorMessage}` : "",
                        })}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title={messages.history.detections}>
                {history.detections.length === 0 ? (
                  <p className="muted">{messages.history.noDetections}</p>
                ) : (
                  <ul className="note-list">
                    {history.detections.map((detection) => (
                      <li key={detection.id}>
                        {t(messages.history.detectionLine, {
                          wording: detection.wording,
                          path: detection.path,
                          severity: detection.severity,
                          confidence: detection.confidence,
                        })}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title={messages.history.cleanup}>
                {history.cleanups.length === 0 ? (
                  <p className="muted">{messages.history.noCleanups}</p>
                ) : (
                  <ul className="note-list">
                    {history.cleanups.map((cleanup) => (
                      <li key={cleanup.id}>
                        {t(messages.history.cleanupLine, {
                          category: cleanup.category,
                          status: cleanup.status,
                          started: cleanup.startedAt,
                          deleted:
                            cleanup.filesDeleted === null
                              ? ""
                              : `, deleted ${cleanup.filesDeleted}`,
                          bytes:
                            cleanup.bytesFreed === null ? "" : `, ${cleanup.bytesFreed} bytes`,
                        })}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
              <HistorySection title={messages.history.quarantine}>
                {history.quarantines.length === 0 ? (
                  <p className="muted">{messages.history.noQuarantines}</p>
                ) : (
                  <ul className="note-list">
                    {history.quarantines.map((item) => (
                      <li key={item.id}>
                        {t(messages.history.quarantineLine, {
                          path: item.originalPath,
                          reason: item.reason,
                          status: item.status,
                          time: item.quarantinedAt,
                        })}
                      </li>
                    ))}
                  </ul>
                )}
              </HistorySection>
            </>
          )}
        </>
      ) : error ? null : (
        <EmptyState detail={messages.history.loadingDetail} />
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
