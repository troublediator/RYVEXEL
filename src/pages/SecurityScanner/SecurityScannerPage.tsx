import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import {
  cancelScan,
  getLatestScan,
  getScanProfiles,
  getScanResults,
  getScanStatus,
  listenProgress,
  pauseScan,
  resumeScan,
  startProfileScan,
  startScan,
} from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type ScanProfile,
  type ScanResultsResponse,
} from "../../types/ipc";

export function SecurityScannerPage() {
  const { messages, t } = useLocale();
  const [root, setRoot] = useState("");
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [results, setResults] = useState<ScanResultsResponse | null>(null);
  const [progressPath, setProgressPath] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const [paused, setPaused] = useState(false);
  const [profiles, setProfiles] = useState<ScanProfile[]>([]);

  useEffect(() => {
    let cancelled = false;
    getScanProfiles()
      .then((value) => {
        if (!cancelled) {
          setProfiles(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled && isAppError(reason) && reason.code !== "IPC_UNAVAILABLE") {
          setError(reason);
        }
      });
    getLatestScan()
      .then((value) => {
        if (!cancelled && value) {
          setResults(value);
          setSessionId(value.session.id);
          setPaused(value.session.status === "paused");
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled && isAppError(reason) && reason.code !== "IPC_UNAVAILABLE") {
          setError(reason);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!sessionId || !busy) {
      return;
    }
    const refresh = () => {
      getScanResults(sessionId).then(setResults).catch(() => undefined);
      getScanStatus(sessionId)
        .then((session) => {
          if (session.status !== "running") {
            setBusy(false);
            setPaused(session.status === "paused");
          }
        })
        .catch(() => undefined);
    };
    let stopProgress: (() => void) | undefined;
    let stopDone: (() => void) | undefined;
    let stopCancel: (() => void) | undefined;
    listenProgress("scan:progress", (payload) => {
      if (payload.sessionId === sessionId) {
        setProgressPath(payload.currentPath);
      }
    }).then((fn) => {
      stopProgress = fn;
    });
    listenProgress("scan:completed", refresh).then((fn) => {
      stopDone = fn;
    });
    listenProgress("scan:cancelled", refresh).then((fn) => {
      stopCancel = fn;
    });
    let stopPause: (() => void) | undefined;
    listenProgress("scan:paused", refresh).then((fn) => {
      stopPause = fn;
    });
    const timer = window.setInterval(refresh, 500);
    return () => {
      window.clearInterval(timer);
      stopProgress?.();
      stopDone?.();
      stopCancel?.();
      stopPause?.();
    };
  }, [busy, sessionId]);

  async function beginScan(start: () => Promise<{ sessionId: string }>) {
    setError(null);
    try {
      const started = await start();
      setSessionId(started.sessionId);
      setPaused(false);
      setBusy(true);
    } catch (reason: unknown) {
      setBusy(false);
      setError(
        isAppError(reason)
          ? reason
          : { code: "IPC_ERROR", message: messages.scanner.startError, details: null },
      );
    }
  }

  async function onScan(event: FormEvent) {
    event.preventDefault();
    await beginScan(() => startScan(root));
  }

  return (
    <>
      <PageHeader
        title={messages.scanner.title}
        description={messages.scanner.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <section className="panel">
        <h2>{messages.scanner.profilesTitle}</h2>
        <p className="muted">{messages.scanner.profilesHelp}</p>
        {profiles.map((profile) => (
          <div key={profile.kind} style={{ marginTop: 12 }}>
            <button
              className="button"
              type="button"
              disabled={busy || paused || profile.roots.length === 0}
              onClick={() =>
                beginScan(() => startProfileScan(profile.kind === "full" ? "full" : "quick"))
              }
            >
              {profile.kind === "full"
                ? messages.scanner.fullScan
                : messages.scanner.quickScan}
            </button>
            <ul className="note-list">
              {profile.roots.map((item) => (
                <li key={`${profile.kind}-${item.path}`}>
                  {item.label}: {item.path}
                </li>
              ))}
              {profile.unavailable.map((item) => (
                <li key={`${profile.kind}-${item.label}`}>
                  {item.label}: {item.reason}
                </li>
              ))}
              {profile.notes.map((note) => (
                <li key={`${profile.kind}-${note}`}>{note}</li>
              ))}
            </ul>
          </div>
        ))}
      </section>
      <form className="panel form-grid" onSubmit={onScan} style={{ marginTop: 16 }}>
        <div className="field">
          <label htmlFor="scan-root">{messages.common.directoryPath}</label>
          <input
            id="scan-root"
            value={root}
            onChange={(event) => setRoot(event.target.value)}
            placeholder={messages.common.pathPlaceholder}
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            {messages.scanner.scanDirectory}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!busy || !sessionId}
            onClick={() => {
              if (!sessionId) return;
              pauseScan(sessionId).catch((reason: unknown) => {
                if (isAppError(reason)) setError(reason);
              });
            }}
          >
            {messages.common.pause}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!paused || !sessionId}
            onClick={() => {
              if (!sessionId) {
                return;
              }
              setPaused(false);
              setBusy(true);
              resumeScan(sessionId).catch((reason: unknown) => {
                setBusy(false);
                setPaused(true);
                if (isAppError(reason)) {
                  setError(reason);
                }
              });
            }}
          >
            {messages.common.resume}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={(!busy && !paused) || !sessionId}
            onClick={() => {
              if (!sessionId) return;
              cancelScan(sessionId).catch((reason: unknown) => {
                if (isAppError(reason)) setError(reason);
              });
            }}
          >
            {messages.common.cancel}
          </button>
        </div>
        {busy ? (
          <p className="status-text">
            {t(messages.scanner.scanning, { path: progressPath || root })}
          </p>
        ) : null}
        {paused ? <p className="status-text">{messages.scanner.paused}</p> : null}
      </form>
      <div style={{ marginTop: 16 }}>
        {results ? (
          <section className="panel">
            <p>
              {t(messages.scanner.sessionLine, {
                status: results.session.status,
                checked: results.session.filesChecked,
                skipped: results.session.filesSkipped,
              })}
            </p>
            <ThreatResults scan={results.threatScan} />
            <FileTable files={results.files} />
          </section>
        ) : (
          <EmptyState detail={messages.scanner.emptyDetail} />
        )}
      </div>
    </>
  );
}

function ThreatResults({ scan }: { scan: ScanResultsResponse["threatScan"] }) {
  const { messages, t } = useLocale();

  if (!scan) {
    return <p className="muted">{messages.scanner.threatMissing}</p>;
  }

  return (
    <>
      <p className="muted">
        {t(messages.scanner.threatAnalyzed, {
          analyzed: scan.filesAnalyzed,
          skipped: scan.filesSkipped,
          corrupt: scan.corruptPeFiles,
        })}
      </p>
      <ul className="note-list">
        {scan.status.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      <p className="muted">
        {t(messages.scanner.authenticodeLine, {
          authenticode: scan.status.authenticode,
          yara: scan.status.yara.rulesInstalled ? messages.yes : messages.no,
          indicators: scan.status.indicatorDatabaseInstalled ? messages.yes : messages.no,
          version: scan.status.indicatorVersion || messages.notAvailable,
          license: scan.status.indicatorLicense || messages.notAvailable,
        })}
      </p>
      <h2>{messages.scanner.storedFindings}</h2>
      {scan.detections.length === 0 ? (
        <p className="muted">{messages.scanner.noFindings}</p>
      ) : (
        <ul className="note-list">
          {scan.detections.map((detection) => (
            <li key={detection.id}>
              {t(messages.scanner.findingLine, {
                wording: detection.wording,
                path: detection.path,
                severity: detection.severity,
                confidence: detection.confidence,
                source: detection.ruleSource,
              })}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
