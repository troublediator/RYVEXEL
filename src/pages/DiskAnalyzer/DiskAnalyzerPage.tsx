import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { FileTable } from "../../components/FileTable";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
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
  const { messages, t } = useLocale();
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
          : { code: "IPC_ERROR", message: messages.disk.startError, details: null },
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
        title={messages.disk.title}
        description={messages.disk.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <section className="panel" style={{ marginBottom: 16 }}>
        <h2>{messages.disk.mountsTitle}</h2>
        {mounts ? (
          <>
            <p className="muted">{mounts.hostLabel}</p>
            <ul className="note-list">
              {mounts.notes.map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
            {mounts.filesystems.length === 0 ? (
              <p className="muted">{messages.disk.mountsEmpty}</p>
            ) : (
              <ul className="note-list">
                {mounts.filesystems.map((item) => (
                  <li key={item.mountPath}>
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => setRoot(item.mountPath)}
                    >
                      {t(messages.disk.useMount, { path: item.mountPath })}
                    </button>{" "}
                    {t(messages.disk.mountUsed, {
                      fs: item.filesystem,
                      used: item.totalBytes - item.freeBytes,
                      free: item.freeBytes,
                      total: item.totalBytes,
                    })}
                  </li>
                ))}
              </ul>
            )}
          </>
        ) : (
          <p className="muted">{messages.disk.mountsLoading}</p>
        )}
      </section>
      <form className="panel form-grid" onSubmit={onAnalyze}>
        <div className="field">
          <label htmlFor="disk-root">{messages.common.directoryPath}</label>
          <input
            id="disk-root"
            value={root}
            onChange={(event) => setRoot(event.target.value)}
            placeholder={messages.common.pathPlaceholder}
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            {messages.disk.analyze}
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
          <button className="button secondary" type="button" onClick={onCancel} disabled={!busy && !paused}>
            {messages.common.cancel}
          </button>
        </div>
        {busy ? (
          <p className="status-text">{t(messages.disk.walking, { path: progressPath || root })}</p>
        ) : null}
        {paused ? (
          <p className="status-text">{messages.disk.paused}</p>
        ) : null}
      </form>
      <div style={{ marginTop: 16 }}>
        {analysis ? (
          <section className="panel">
            <p>
              {t(messages.disk.sessionLine, {
                status: analysis.session.status,
                checked: analysis.session.filesChecked,
                skipped: analysis.session.filesSkipped,
              })}
            </p>
            <p>{t(messages.disk.totalSize, { bytes: analysis.totalBytes })}</p>
            <p>
              {analysis.allocatedBytes === null
                ? messages.disk.allocatedMissing
                : t(messages.disk.allocated, { bytes: analysis.allocatedBytes })}
            </p>
            <p className="muted">{messages.disk.detectorNote}</p>
            <h2>{messages.disk.folderNav}</h2>
            <p className="muted">{messages.disk.folderNavHelp}</p>
            <div className="actions" style={{ flexWrap: "wrap", marginBottom: 8 }}>
              <button
                className="button secondary"
                type="button"
                disabled={browsePath === null}
                onClick={() => setBrowsePath(parentBrowsePath(browsePath))}
              >
                {messages.disk.back}
              </button>
              <button
                className="button secondary"
                type="button"
                disabled={browsePath === null}
                onClick={() => setBrowsePath(null)}
              >
                {messages.disk.walkRoot}
              </button>
              <span className="muted">
                {t(messages.disk.currentFolder, {
                  path: browsePath ?? messages.disk.entireWalk,
                })}
              </span>
            </div>
            {foldersForBrowse(analysis.largestFolders, browsePath).length === 0 ? (
              <p className="muted">
                {browsePath
                  ? messages.disk.noChildFolders
                  : messages.disk.noCheckedFiles}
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
                      {t(messages.disk.openFolder, { path: folder.path })}
                    </button>{" "}
                    <button
                      className="button secondary"
                      type="button"
                      onClick={() => setRoot(folder.path)}
                    >
                      {messages.disk.useForAnalyze}
                    </button>{" "}
                    {fileCountLabel(folder.fileCount, messages)}, {folder.sizeBytes} bytes
                  </li>
                ))}
              </ul>
            )}
            <h2>{messages.disk.byExtension}</h2>
            {analysis.typeTotals.length === 0 ? (
              <p className="muted">{messages.disk.noCheckedFiles}</p>
            ) : (
              <ul className="note-list">
                {analysis.typeTotals.map((item) => (
                  <li key={item.extension}>
                    {item.extension}: {fileCountLabel(item.fileCount, messages)}, {item.sizeBytes} bytes
                  </li>
                ))}
              </ul>
            )}
            <div className="form-grid">
              <div className="field">
                <label htmlFor="disk-file-search">{messages.disk.searchFiles}</label>
                <input
                  id="disk-file-search"
                  value={fileQuery}
                  onChange={(event) => setFileQuery(event.target.value)}
                  autoComplete="off"
                />
              </div>
              <div className="field">
                <label htmlFor="disk-file-sort">{messages.disk.sortFiles}</label>
                <select
                  id="disk-file-sort"
                  value={fileSort}
                  onChange={(event) => setFileSort(event.target.value as FileSort)}
                >
                  <option value="size">{messages.disk.sortSize}</option>
                  <option value="modified">{messages.disk.sortModified}</option>
                  <option value="name">{messages.disk.sortName}</option>
                </select>
              </div>
            </div>
            <h2>{messages.disk.duplicates}</h2>
            <p className="muted">{messages.disk.duplicatesHelp}</p>
            {analysis.duplicates.length === 0 ? (
              <p className="muted">{messages.disk.noDuplicates}</p>
            ) : (
              <DuplicateGroups
                groups={duplicatesForBrowse(analysis.duplicates, browsePath)}
                query={fileQuery}
              />
            )}
            <h2>{messages.disk.largestFiles}</h2>
            <p className="muted">
              {t(messages.disk.largestFilesHelp, {
                listed: analysis.listedFileCount,
                stored: analysis.storedFileCount,
              })}
            </p>
            {visibleFiles(
              filesForBrowse(analysis.files, browsePath),
              fileQuery,
              fileSort,
            ).length === 0 && filesForBrowse(analysis.files, browsePath).length > 0 ? (
              <p className="muted">{messages.disk.noSearchMatch}</p>
            ) : filesForBrowse(analysis.files, browsePath).length === 0 ? (
              <p className="muted">{messages.disk.noFilesInFolder}</p>
            ) : (
              <FileTable
                files={visibleFiles(
                  filesForBrowse(analysis.files, browsePath),
                  fileQuery,
                  fileSort,
                )}
              />
            )}
            <h2>{messages.disk.appGroups}</h2>
            <GroupingResults grouping={analysis.grouping} />
          </section>
        ) : (
          <EmptyState detail={messages.disk.emptyDetail} />
        )}
      </div>
    </>
  );
}

function fileCountLabel(count: number, messages: { disk: { fileLabel: string; filesLabel: string } }): string {
  return count === 1 ? messages.disk.fileLabel : messages.disk.filesLabel.replace("{count}", String(count));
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
  const { messages, t } = useLocale();
  const needle = query.trim().toLowerCase();
  const visible = needle
    ? groups.filter(
        (group) =>
          group.sha256.toLowerCase().includes(needle) ||
          group.members.some((path) => path.toLowerCase().includes(needle)),
      )
    : groups;

  if (visible.length === 0) {
    return <p className="muted">{messages.disk.noDuplicatesMatch}</p>;
  }

  const reclaimable = visible.reduce((sum, group) => sum + group.wastedBytes, 0);

  return (
    <>
      <p>
        {t(messages.disk.groupsLine, { count: visible.length, bytes: reclaimable })}
      </p>
      <ul className="note-list">
        {visible.map((group) => (
          <li key={group.id}>
            <p>
              {t(messages.disk.groupPaths, {
                members: group.members.length,
                size: group.sizeBytes,
                wasted: group.wastedBytes,
                hardlink: group.hardlinkOnly ? messages.disk.hardlinkOnly : "",
                hash: group.sha256.slice(0, 12),
              })}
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
  const { messages, t } = useLocale();
  if (!grouping) {
    return (
      <p className="muted">{messages.disk.groupingMissing}</p>
    );
  }

  return (
    <>
      <p className="muted">
        {t(messages.disk.groupingSummary, {
          count: grouping.applicationRecordCount,
          threshold: grouping.threshold,
        })}
      </p>
      {grouping.unavailableSignals.length > 0 ? (
        <p className="muted">
          {t(messages.disk.unavailableSignals, {
            signals: grouping.unavailableSignals.join(", "),
          })}
        </p>
      ) : null}
      {grouping.notes.length > 0 ? (
        <ul className="note-list">
          {grouping.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      ) : null}
      {grouping.groups.length === 0 ? (
        <p className="muted">{messages.disk.noGroups}</p>
      ) : (
        <ul className="note-list">
          {grouping.groups.map((group) => (
            <li key={group.applicationId}>
              <p>
                {t(messages.disk.groupSummary, {
                  name: group.displayName,
                  members: group.members.length,
                  bytes: group.totalBytes,
                  confidence: group.confidence.toFixed(2),
                  primary: group.primaryPath ? `, primary path ${group.primaryPath}` : "",
                  config: group.configBytes,
                  cache: group.cacheBytes,
                  logs: group.logBytes,
                })}
              </p>
              <ul className="note-list">
                {group.members.map((member) => (
                  <li key={member.path}>
                    {t(messages.disk.memberLine, {
                      path: member.path,
                      confidence: member.confidence.toFixed(2),
                      bytes: member.sizeBytes,
                      signals: member.signalsJson ? `. Signals: ${member.signalsJson}` : "",
                    })}
                  </li>
                ))}
              </ul>
            </li>
          ))}
        </ul>
      )}
      {grouping.possibleLinks.length > 0 ? (
        <>
          <h2>{messages.disk.possibleLinks}</h2>
          <p className="muted">{messages.disk.possibleLinksHelp}</p>
          <ul className="note-list">
            {grouping.possibleLinks.map((link) => (
              <li key={`${link.applicationId}:${link.path}`}>
                {t(messages.disk.possibleLinkLine, {
                  path: link.path,
                  name: link.applicationName,
                  confidence: link.confidence.toFixed(2),
                  reason: link.reason,
                  signals: link.signalsJson ? ` Signals: ${link.signalsJson}` : "",
                })}
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </>
  );
}
