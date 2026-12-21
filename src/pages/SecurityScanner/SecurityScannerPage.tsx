import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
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
          : { code: "IPC_ERROR", message: "Directory walk could not start.", details: null },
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
        title="Security Scanner"
        description="Scan one selected directory with the local detector. This page shows only stored results. It does not promise complete detection and does not replace Microsoft Defender."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <section className="panel">
        <h2>Quick Scan and Full Scan</h2>
        <p className="muted">
          These profiles scan only roots that exist on this host. Missing Windows locations are listed as unavailable. An empty indicator database is not a clean-machine result.
        </p>
        {profiles.map((profile) => (
          <div key={profile.kind} style={{ marginTop: 12 }}>
            <button
              className="button"
              type="button"
              disabled={busy || paused || profile.roots.length === 0}
              onClick={() => beginScan(() => startProfileScan(profile.kind === "full" ? "full" : "quick"))}
            >
              {profile.kind === "full" ? "Full Scan" : "Quick Scan"}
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
          <label htmlFor="scan-root">Directory path</label>
          <input
            id="scan-root"
            value={root}
            onChange={(event) => setRoot(event.target.value)}
            placeholder="/absolute/path"
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            Scan directory
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!busy || !sessionId}
            onClick={() => {
              if (!sessionId) {
                return;
              }
              pauseScan(sessionId).catch((reason: unknown) => {
                if (isAppError(reason)) {
                  setError(reason);
                }
              });
            }}
          >
            Pause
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
            Resume
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={(!busy && !paused) || !sessionId}
            onClick={() => {
              if (!sessionId) {
                return;
              }
              cancelScan(sessionId).catch((reason: unknown) => {
                if (isAppError(reason)) {
                  setError(reason);
                }
              });
            }}
          >
            Cancel
          </button>
        </div>
        {busy ? <p className="status-text">Scanning {progressPath || root}</p> : null}
        {paused ? (
          <p className="status-text">Scan paused. A checkpoint was saved, and Resume continues from that checkpoint.</p>
        ) : null}
      </form>
      <div style={{ marginTop: 16 }}>
        {results ? (
          <section className="panel">
            <p>
              Session {results.session.status}: {results.session.filesChecked} files checked,{" "}
              {results.session.filesSkipped} skipped.
            </p>
            <ThreatResults scan={results.threatScan} />
            <FileTable files={results.files} />
          </section>
        ) : (
          <EmptyState detail="Choose a directory to scan. This page shows only stored results and does not show sample detections." />
        )}
      </div>
    </>
  );
}

function ThreatResults({ scan }: { scan: ScanResultsResponse["threatScan"] }) {
  if (!scan) {
    return (
      <p className="muted">
        Threat detection results have not been stored for this session. No detections are invented.
      </p>
    );
  }

  return (
    <>
      <p className="muted">
        Analyzed {scan.filesAnalyzed} files, skipped {scan.filesSkipped}, corrupt PE files{" "}
        {scan.corruptPeFiles}.
      </p>
      <ul className="note-list">
        {scan.status.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      <p className="muted">
        Authenticode: {scan.status.authenticode}. YARA rules installed:{" "}
        {scan.status.yara.rulesInstalled ? "yes" : "no"}. Indicator database installed:{" "}
        {scan.status.indicatorDatabaseInstalled ? "yes" : "no"}. Version{" "}
        {scan.status.indicatorVersion || "unspecified"}. License{" "}
        {scan.status.indicatorLicense || "unspecified"}.
      </p>
      <h2>Stored findings</h2>
      {scan.detections.length === 0 ? (
        <p className="muted">
          No findings were stored for this session. That is not a statement that the files are clean.
        </p>
      ) : (
        <ul className="note-list">
          {scan.detections.map((detection) => (
            <li key={detection.id}>
              {detection.wording} {detection.path}. Severity {detection.severity}, confidence{" "}
              {detection.confidence}. Source {detection.ruleSource}.
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
