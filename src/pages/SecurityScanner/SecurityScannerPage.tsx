import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
import {
  cancelScan,
  getLatestScan,
  getScanResults,
  getScanStatus,
  listenProgress,
  startScan,
} from "../../services/ipc";
import { isAppError, type AppError, type ScanResultsResponse } from "../../types/ipc";

export function SecurityScannerPage() {
  const [root, setRoot] = useState("");
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [results, setResults] = useState<ScanResultsResponse | null>(null);
  const [progressPath, setProgressPath] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getLatestScan()
      .then((value) => {
        if (!cancelled && value) {
          setResults(value);
          setSessionId(value.session.id);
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
    const timer = window.setInterval(refresh, 500);
    return () => {
      window.clearInterval(timer);
      stopProgress?.();
      stopDone?.();
      stopCancel?.();
    };
  }, [busy, sessionId]);

  async function onScan(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const started = await startScan(root);
      setSessionId(started.sessionId);
    } catch (reason: unknown) {
      setBusy(false);
      setError(
        isAppError(reason)
          ? reason
          : { code: "IPC_ERROR", message: "Directory walk could not start.", details: null },
      );
    }
  }

  return (
    <>
      <PageHeader
        title="Security Scanner"
        description="Custom directory walk only. Quick Scan, Full Scan, hash databases, and YARA are not installed."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <form className="panel form-grid" onSubmit={onScan}>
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
            Walk directory
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!busy || !sessionId}
            onClick={() => sessionId && cancelScan(sessionId)}
          >
            Cancel
          </button>
        </div>
        {busy ? <p className="status-text">Walking {progressPath || root}</p> : null}
      </form>
      <div style={{ marginTop: 16 }}>
        {results ? (
          <section className="panel">
            <p>
              Session {results.session.status}: {results.session.filesChecked} files checked,{" "}
              {results.session.filesSkipped} skipped.
            </p>
            <p className="muted">
              No threat database or YARA rules are installed. Walked files are listed as filesystem
              objects, not as detections.
            </p>
            <FileTable files={results.files} />
          </section>
        ) : (
          <EmptyState detail="Choose a directory to walk. This page does not show sample detections." />
        )}
      </div>
    </>
  );
}
