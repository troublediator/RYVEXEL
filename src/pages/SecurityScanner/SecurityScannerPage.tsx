import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import { getLatestScan, getScanProfiles, getScanResults, startProfileScan, startScan } from "../../services/ipc";
import { useScanTask } from "../../services/useScanTask";
import {
  isAppError,
  toAppError,
  type AppError,
  type ScanProfile,
  type ScanResultsResponse,
} from "../../types/ipc";

const PAGE_SIZE = 100;

export function SecurityScannerPage() {
  const { messages, t } = useLocale();
  const [root, setRoot] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const [profiles, setProfiles] = useState<ScanProfile[]>([]);
  const [confirmFull, setConfirmFull] = useState(false);
  const [query, setQuery] = useState("");
  const [offset, setOffset] = useState(0);
  const [paged, setPaged] = useState(false);
  const task = useScanTask<ScanResultsResponse>({
    load: (id) => getScanResults(id),
    progressEvent: "scan:progress",
    doneEvent: "scan:completed",
    startError: messages.scanner.startError,
    actionError: messages.common.actionError,
    onError: setError,
  });
  const { sessionId, result: results, busy, paused, pending, progressPath, adopt, setResult } = task;
  const blocked = busy || paused || pending;

  useEffect(() => {
    let cancelled = false;
    const fail = (reason: unknown) => {
      if (!cancelled && isAppError(reason) && reason.code !== "IPC_UNAVAILABLE") {
        setError(reason);
      }
    };
    getScanProfiles()
      .then((value) => {
        if (!cancelled) {
          setProfiles(value);
        }
      })
      .catch(fail);
    getLatestScan()
      .then((value) => {
        if (!cancelled && value) {
          adopt(value);
        }
      })
      .catch(fail);
    return () => {
      cancelled = true;
    };
  }, [adopt]);

  useEffect(() => {
    if (!paged || !sessionId || busy) {
      return;
    }
    let cancelled = false;
    getScanResults(sessionId, offset, query.trim())
      .then((value) => {
        if (!cancelled) {
          setResult(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled) {
          setError(toAppError(reason, messages.common.actionError));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [busy, messages.common.actionError, offset, paged, query, sessionId, setResult]);

  function resetPaging() {
    setQuery("");
    setOffset(0);
    setPaged(false);
  }

  async function onScan(event: FormEvent) {
    event.preventDefault();
    await task.start(() => startScan(root), resetPaging);
  }

  function goTo(next: number) {
    setOffset(next);
    setPaged(true);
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
            {profile.kind === "full" && profile.roots.length > 0 ? (
              <label style={{ display: "block", marginBottom: 8 }}>
                <input
                  type="checkbox"
                  checked={confirmFull}
                  disabled={blocked}
                  onChange={(event) => setConfirmFull(event.target.checked)}
                />{" "}
                {t(messages.scanner.confirmFull, { count: profile.roots.length })}
              </label>
            ) : null}
            <button
              className="button"
              type="button"
              disabled={
                blocked || profile.roots.length === 0 || (profile.kind === "full" && !confirmFull)
              }
              onClick={() => {
                const full = profile.kind === "full";
                void task.start(
                  () => startProfileScan(full ? "full" : "quick", full && confirmFull),
                  () => {
                    resetPaging();
                    setConfirmFull(false);
                  },
                );
              }}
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
                <li key={`${profile.kind}-${item.label}-${item.path ?? ""}`}>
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
          <button className="button" type="submit" disabled={blocked || root.trim() === ""}>
            {messages.scanner.scanDirectory}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!busy || pending || !sessionId}
            onClick={() => void task.pause()}
          >
            {messages.common.pause}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={!paused || pending || !sessionId}
            onClick={() => void task.resume()}
          >
            {messages.common.resume}
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={(!busy && !paused) || pending || !sessionId}
            onClick={() => void task.cancel()}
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
            {results.session.errorMessage ? (
              <p className="status-text">
                {t(messages.common.sessionError, { message: results.session.errorMessage })}
              </p>
            ) : null}
            <ThreatResults scan={results.threatScan} />
            <div className="field" style={{ margin: "12px 0" }}>
              <label htmlFor="scan-file-search">{messages.scanner.searchFiles}</label>
              <input
                id="scan-file-search"
                type="search"
                maxLength={100}
                value={query}
                disabled={busy}
                onChange={(event) => {
                  setQuery(event.target.value);
                  goTo(0);
                }}
                autoComplete="off"
              />
            </div>
            {results.totalFiles > 0 ? (
              <p className="muted">
                {t(messages.common.pageRange, {
                  from: offset + 1,
                  to: offset + results.files.length,
                  total: results.totalFiles,
                })}
              </p>
            ) : null}
            {query.trim() && results.files.length === 0 ? (
              <p className="muted">{messages.scanner.noSearchMatch}</p>
            ) : (
              <FileTable files={results.files} />
            )}
            {results.totalFiles > PAGE_SIZE || offset > 0 ? (
              <div className="actions">
                <button
                  className="button secondary"
                  type="button"
                  disabled={busy || offset === 0}
                  onClick={() => goTo(Math.max(0, offset - PAGE_SIZE))}
                >
                  {messages.common.previousPage}
                </button>
                <button
                  className="button secondary"
                  type="button"
                  disabled={busy || offset + PAGE_SIZE >= results.totalFiles}
                  onClick={() => goTo(offset + PAGE_SIZE)}
                >
                  {messages.common.nextPage}
                </button>
              </div>
            ) : null}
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
