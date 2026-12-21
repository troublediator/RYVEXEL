import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
import {
  cancelScan,
  getDiskAnalysis,
  getLatestDiskAnalysis,
  getScanStatus,
  listenProgress,
  listMountedFilesystems,
  pauseScan,
  resumeScan,
  startDiskAnalysis,
} from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type DetectedFileRecord,
  type DiskAnalysisResponse,
  type DiskFolderTotal,
  type DuplicateGroupRecord,
  type MountedFilesystemList,
} from "../../types/ipc";

type FileSort = "size" | "modified" | "name";

export function DiskAnalyzerPage() {
  const [root, setRoot] = useState("");
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [analysis, setAnalysis] = useState<DiskAnalysisResponse | null>(null);
  const [progressPath, setProgressPath] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const [paused, setPaused] = useState(false);
  const [mounts, setMounts] = useState<MountedFilesystemList | null>(null);
  const [fileQuery, setFileQuery] = useState("");
  const [fileSort, setFileSort] = useState<FileSort>("size");
  const [browsePath, setBrowsePath] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listMountedFilesystems()
      .then((value) => {
        if (!cancelled) {
          setMounts(value);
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
    let cancelled = false;
    getLatestDiskAnalysis()
      .then((value) => {
        if (!cancelled && value) {
          setAnalysis(value);
          setSessionId(value.session.id);
          setPaused(value.session.status === "paused");
          setBrowsePath(null);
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
    let unlistenProgress: (() => void) | undefined;
    let unlistenDone: (() => void) | undefined;
    const refresh = () => {
      getDiskAnalysis(sessionId)
        .then(setAnalysis)
        .catch((reason: unknown) => {
          if (isAppError(reason)) {
            setError(reason);
          }
        });
      getScanStatus(sessionId)
        .then((session) => {
          if (session.status !== "running") {
            setBusy(false);
            setPaused(session.status === "paused");
          }
        })
        .catch(() => undefined);
    };
    listenProgress("disk:progress", (payload) => {
      if (payload.sessionId === sessionId) {
        setProgressPath(payload.currentPath);
      }
    }).then((fn) => {
      unlistenProgress = fn;
    });
    listenProgress("disk:completed", refresh).then((fn) => {
      unlistenDone = fn;
    });
    let unlistenPaused: (() => void) | undefined;
    listenProgress("scan:paused", refresh).then((fn) => {
      unlistenPaused = fn;
    });
    const timer = window.setInterval(refresh, 500);
    return () => {
      window.clearInterval(timer);
      unlistenProgress?.();
      unlistenDone?.();
      unlistenPaused?.();
    };
  }, [busy, sessionId]);

  async function onAnalyze(event: FormEvent) {
    event.preventDefault();
    setError(null);
    try {
      const started = await startDiskAnalysis(root);
      setSessionId(started.sessionId);
      setPaused(false);
      setBusy(true);
      setBrowsePath(null);
      setFileQuery("");
    } catch (reason: unknown) {
      setBusy(false);
      setError(
        isAppError(reason)
          ? reason
          : { code: "IPC_ERROR", message: "Directory analysis could not start.", details: null },
      );
    }
  }

  async function onCancel() {
    if (!sessionId) {
      return;
    }
    try {
      await cancelScan(sessionId);
    } catch (reason: unknown) {
      if (isAppError(reason)) {
        setError(reason);
      }
    }
  }

  return (
    <>
      <PageHeader
        title="Disk Analyzer"
        description="Analyze one selected directory. Mounted filesystems below are read from this host. Walked file sizes come only from that walk."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <section className="panel" style={{ marginBottom: 16 }}>
        <h2>Mounted filesystems</h2>
        {mounts ? (
          <>
            <p className="muted">{mounts.hostLabel}</p>
            <ul className="note-list">
              {mounts.notes.map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
            {mounts.filesystems.length === 0 ? (
              <p className="muted">No mounted filesystem sizes are available from this host.</p>
            ) : (
              <ul className="note-list">
                {mounts.filesystems.map((item) => (
                  <li key={item.mountPath}>
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => setRoot(item.mountPath)}
                    >
                      Use {item.mountPath}
                    </button>{" "}
                    {item.filesystem}: {item.totalBytes - item.freeBytes} used, {item.freeBytes} free of {item.totalBytes} bytes
                  </li>
                ))}
              </ul>
            )}
          </>
        ) : (
          <p className="muted">Mounted filesystems have not been read. No drive letters are shown.</p>
        )}
      </section>
      <form className="panel form-grid" onSubmit={onAnalyze}>
        <div className="field">
          <label htmlFor="disk-root">Directory path</label>
          <input
            id="disk-root"
            value={root}
            onChange={(event) => setRoot(event.target.value)}
            placeholder="/absolute/path"
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            Analyze directory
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
          <button className="button secondary" type="button" onClick={onCancel} disabled={!busy && !paused}>
            Cancel
          </button>
        </div>
        {busy ? (
          <p className="status-text">Walking {progressPath || root}</p>
        ) : null}
        {paused ? (
          <p className="status-text">Scan paused. A checkpoint was saved, and Resume continues from that checkpoint.</p>
        ) : null}
      </form>
      <div style={{ marginTop: 16 }}>
        {analysis ? (
          <section className="panel">
            <p>
              Session {analysis.session.status}: {analysis.session.filesChecked} files checked,{" "}
              {analysis.session.filesSkipped} skipped.
            </p>
            <p>Total size of checked files: {analysis.totalBytes} bytes.</p>
            <p>
              Allocated size:{" "}
              {analysis.allocatedBytes === null
                ? "not available for every file"
                : `${analysis.allocatedBytes} bytes`}
            </p>
            <p className="muted">
              The local detector is present. This directory walk does not classify files as threats. Security Scanner stores detection results separately. An empty indicator database is not a clean-machine result.
            </p>
            <h2>Folder navigation</h2>
            <p className="muted">
              Drill into stored folder totals from this walk. Back returns one level. This does not
              invent folders that were not part of the walk. Use still fills the analyze path field.
            </p>
            <div className="actions" style={{ flexWrap: "wrap", marginBottom: 8 }}>
              <button
                className="button secondary"
                type="button"
                disabled={browsePath === null}
                onClick={() => setBrowsePath(parentBrowsePath(browsePath))}
              >
                Back
              </button>
              <button
                className="button secondary"
                type="button"
                disabled={browsePath === null}
                onClick={() => setBrowsePath(null)}
              >
                Walk root
              </button>
              <span className="muted">
                Current folder: {browsePath ?? "(entire walk result)"}
              </span>
            </div>
            {foldersForBrowse(analysis.largestFolders, browsePath).length === 0 ? (
              <p className="muted">
                {browsePath
                  ? "No further stored child folders under this path."
                  : "No checked files are stored for this walk."}
              </p>
            ) : (
              <ul className="note-list">
                {foldersForBrowse(analysis.largestFolders, browsePath).map((folder) => (
                  <li key={folder.path}>
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => setBrowsePath(folder.path)}
                    >
                      Open {folder.path}
                    </button>{" "}
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => setRoot(folder.path)}
                    >
                      Use for analyze
                    </button>{" "}
                    {fileCountLabel(folder.fileCount)}, {folder.sizeBytes} bytes
                  </li>
                ))}
              </ul>
            )}
            <h2>Size by extension</h2>
            {analysis.typeTotals.length === 0 ? (
              <p className="muted">No checked files are stored for this walk.</p>
            ) : (
              <ul className="note-list">
                {analysis.typeTotals.map((item) => (
                  <li key={item.extension}>
                    {item.extension}: {fileCountLabel(item.fileCount)}, {item.sizeBytes} bytes
                  </li>
                ))}
              </ul>
            )}
            <div className="form-grid">
              <div className="field">
                <label htmlFor="disk-file-search">Search listed files and duplicates</label>
                <input
                  id="disk-file-search"
                  value={fileQuery}
                  onChange={(event) => setFileQuery(event.target.value)}
                  autoComplete="off"
                />
              </div>
              <div className="field">
                <label htmlFor="disk-file-sort">Sort listed files</label>
                <select
                  id="disk-file-sort"
                  value={fileSort}
                  onChange={(event) => setFileSort(event.target.value as FileSort)}
                >
                  <option value="size">Size</option>
                  <option value="modified">Modified time</option>
                  <option value="name">Name</option>
                </select>
              </div>
            </div>
            <h2>Duplicates</h2>
            <p className="muted">
              Groups use size, then SHA-256. Hard links that share one identity do not add wasted
              bytes. This page does not delete duplicate files. Search and the current folder filter
              both apply. Reclaimable bytes are the sum of wasted bytes across listed groups; nothing
              is deleted automatically.
            </p>
            {analysis.duplicates.length === 0 ? (
              <p className="muted">No duplicate groups were found in this walk.</p>
            ) : (
              <DuplicateGroups
                groups={duplicatesForBrowse(analysis.duplicates, browsePath)}
                query={fileQuery}
              />
            )}
            <h2>Largest files</h2>
            <p className="muted">
              The table lists {analysis.listedFileCount} of {analysis.storedFileCount} stored paths,
              largest first. Search, sort, and the current folder filter apply to those listed paths.
            </p>
            {visibleFiles(
              filesForBrowse(analysis.files, browsePath),
              fileQuery,
              fileSort,
            ).length === 0 && filesForBrowse(analysis.files, browsePath).length > 0 ? (
              <p className="muted">No listed files matched the current search.</p>
            ) : filesForBrowse(analysis.files, browsePath).length === 0 ? (
              <p className="muted">No listed files are under the current folder filter.</p>
            ) : (
              <FileTable
                files={visibleFiles(
                  filesForBrowse(analysis.files, browsePath),
                  fileQuery,
                  fileSort,
                )}
              />
            )}
            <h2>Application groups</h2>
            <GroupingResults grouping={analysis.grouping} />
          </section>
        ) : (
          <EmptyState detail="Enter an absolute directory path to walk real files. No drive sizes are shown until that walk finishes." />
        )}
      </div>
    </>
  );
}

function fileCountLabel(count: number): string {
  return count === 1 ? "1 file" : `${count} files`;
}

function normalizeBrowse(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "");
}

function isUnderBrowse(path: string, browsePath: string | null): boolean {
  if (!browsePath) {
    return true;
  }
  const file = normalizeBrowse(path);
  const root = normalizeBrowse(browsePath);
  return file === root || file.startsWith(`${root}/`);
}

function parentBrowsePath(browsePath: string | null): string | null {
  if (!browsePath) {
    return null;
  }
  const normalized = normalizeBrowse(browsePath);
  const index = normalized.lastIndexOf("/");
  if (index <= 0) {
    return null;
  }
  return normalized.slice(0, index);
}

function foldersForBrowse(
  folders: DiskFolderTotal[],
  browsePath: string | null,
): DiskFolderTotal[] {
  if (!browsePath) {
    return folders;
  }
  const root = normalizeBrowse(browsePath);
  return folders.filter((folder) => {
    const path = normalizeBrowse(folder.path);
    if (path === root || !path.startsWith(`${root}/`)) {
      return false;
    }
    const rest = path.slice(root.length + 1);
    return !rest.includes("/");
  });
}

function filesForBrowse(
  files: DetectedFileRecord[],
  browsePath: string | null,
): DetectedFileRecord[] {
  return files.filter((file) => isUnderBrowse(file.path, browsePath));
}

function duplicatesForBrowse(
  groups: DuplicateGroupRecord[],
  browsePath: string | null,
): DuplicateGroupRecord[] {
  if (!browsePath) {
    return groups;
  }
  return groups.filter((group) => group.members.some((path) => isUnderBrowse(path, browsePath)));
}

function visibleFiles(files: DetectedFileRecord[], query: string, sort: FileSort): DetectedFileRecord[] {
  const needle = query.trim().toLowerCase();
  const filtered = needle
    ? files.filter(
        (file) =>
          file.name.toLowerCase().includes(needle) || file.path.toLowerCase().includes(needle),
      )
    : files.slice();
  filtered.sort((left, right) => {
    if (sort === "name") {
      return left.name.localeCompare(right.name) || left.path.localeCompare(right.path);
    }
    if (sort === "modified") {
      return (right.modifiedAtFs ?? "").localeCompare(left.modifiedAtFs ?? "") || left.path.localeCompare(right.path);
    }
    return right.sizeBytes - left.sizeBytes || left.path.localeCompare(right.path);
  });
  return filtered;
}

function DuplicateGroups({
  groups,
  query,
}: {
  groups: DuplicateGroupRecord[];
  query: string;
}) {
  const needle = query.trim().toLowerCase();
  const visible = needle
    ? groups.filter(
        (group) =>
          group.sha256.toLowerCase().includes(needle) ||
          group.members.some((path) => path.toLowerCase().includes(needle)),
      )
    : groups;

  if (visible.length === 0) {
    return <p className="muted">No duplicate groups matched the current search.</p>;
  }

  const reclaimable = visible.reduce((sum, group) => sum + group.wastedBytes, 0);

  return (
    <>
      <p>
        {visible.length} group{visible.length === 1 ? "" : "s"}, reclaimable {reclaimable} bytes
        across the listed groups.
      </p>
      <ul className="note-list">
        {visible.map((group) => (
          <li key={group.id}>
            <p>
              {group.members.length} paths, {group.sizeBytes} bytes each, wasted {group.wastedBytes}{" "}
              bytes
              {group.hardlinkOnly ? " (hard links only)" : ""}. SHA-256 {group.sha256.slice(0, 12)}…
            </p>
            <ul className="note-list">
              {group.members.map((path) => (
                <li key={path} className="path-cell">
                  {path}
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
    </>
  );
}

function GroupingResults({ grouping }: { grouping: DiskAnalysisResponse["grouping"] }) {
  if (!grouping) {
    return (
      <p className="muted">
        Grouping has not been stored for this session. No application groups are invented.
      </p>
    );
  }

  return (
    <>
      <p className="muted">
        Application records used: {grouping.applicationRecordCount}. Inclusion threshold:{" "}
        {grouping.threshold}. A name match alone does not merge files.
      </p>
      {grouping.unavailableSignals.length > 0 ? (
        <p className="muted">Unavailable signals: {grouping.unavailableSignals.join(", ")}.</p>
      ) : null}
      {grouping.notes.length > 0 ? (
        <ul className="note-list">
          {grouping.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      ) : null}
      {grouping.groups.length === 0 ? (
        <p className="muted">No application groups were formed from the available signals.</p>
      ) : (
        <ul className="note-list">
          {grouping.groups.map((group) => (
            <li key={group.applicationId}>
              <p>
                {group.displayName}: {group.members.length} files, {group.totalBytes} bytes,
                group confidence {group.confidence.toFixed(2)}
                {group.primaryPath ? `, primary path ${group.primaryPath}` : ""}. Config{" "}
                {group.configBytes}, cache {group.cacheBytes}, logs {group.logBytes}.
              </p>
              <ul className="note-list">
                {group.members.map((member) => (
                  <li key={member.path}>
                    <span className="path-cell">{member.path}</span> — confidence{" "}
                    {member.confidence.toFixed(2)}, {member.sizeBytes} bytes
                    {member.signalsJson ? `. Signals: ${member.signalsJson}` : ""}
                  </li>
                ))}
              </ul>
            </li>
          ))}
        </ul>
      )}
      {grouping.possibleLinks.length > 0 ? (
        <>
          <h2>Possible links, not included</h2>
          <p className="muted">
            These paths stay out of group totals. They are not auto-merged.
          </p>
          <ul className="note-list">
            {grouping.possibleLinks.map((link) => (
              <li key={`${link.applicationId}:${link.path}`}>
                <span className="path-cell">{link.path}</span> → {link.applicationName}: confidence{" "}
                {link.confidence.toFixed(2)}. {link.reason}
                {link.signalsJson ? ` Signals: ${link.signalsJson}` : ""}
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </>
  );
}
