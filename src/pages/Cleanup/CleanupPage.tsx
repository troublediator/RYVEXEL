import { useEffect, useMemo, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import type { Messages } from "../../i18n/messages";
import {
  executeCleanupPreview,
  getCleanupCategories,
  previewCleanupDirectory,
} from "../../services/ipc";
import {
  isAppError,
  toAppError,
  type AppError,
  type CleanupCategoryPreview,
  type CleanupPreview,
  type CleanupResult,
} from "../../types/ipc";

function buildEmptyCategories(messages: Messages): CleanupCategoryPreview[] {
  return [
    emptyCategory(
      "temporary_files",
      messages.cleanup.catTemporary,
      messages.cleanup.catTemporaryConsequence,
    ),
    emptyCategory(
      "browser_cache",
      messages.cleanup.catBrowser,
      messages.cleanup.catBrowserConsequence,
    ),
    emptyCategory(
      "application_cache",
      messages.cleanup.catAppCache,
      messages.cleanup.catAppCacheConsequence,
    ),
    emptyCategory("logs", messages.cleanup.catLogs, messages.cleanup.catLogsConsequence),
    {
      ...emptyCategory(
        "recycle_bin",
        messages.cleanup.catRecycle,
        messages.cleanup.catRecycleConsequence,
      ),
      limitation: messages.cleanup.catRecycleLimit,
      deletable: false,
    },
    emptyCategory(
      "old_installers",
      messages.cleanup.catInstallers,
      messages.cleanup.catInstallersConsequence,
    ),
    emptyCategory(
      "crash_dumps",
      messages.cleanup.catDumps,
      messages.cleanup.catDumpsConsequence,
    ),
    {
      ...emptyCategory(
        "temporary_update_files",
        messages.cleanup.catUpdates,
        messages.cleanup.catUpdatesConsequence,
      ),
      limitation: messages.cleanup.catUpdatesLimit,
      deletable: false,
    },
  ];
}

function emptyCategory(id: string, label: string, consequence: string): CleanupCategoryPreview {
  return {
    id,
    label,
    fileCount: 0,
    totalBytes: 0,
    location: "",
    consequence,
    limitation: null,
    deletable: true,
    files: [],
  };
}

export function CleanupPage() {
  const { messages, t } = useLocale();
  const emptyCategories = useMemo(() => buildEmptyCategories(messages), [messages]);
  const [root, setRoot] = useState("");
  const [previewCategories, setPreviewCategories] = useState<CleanupCategoryPreview[] | null>(
    null,
  );
  const [preview, setPreview] = useState<CleanupPreview | null>(null);
  const [result, setResult] = useState<CleanupResult | null>(null);
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const categories = previewCategories ?? emptyCategories;

  useEffect(() => {
    let cancelled = false;
    getCleanupCategories()
      .then((value) => {
        if (!cancelled && value.length > 0) {
          setPreviewCategories((current) => current ?? value);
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

  async function onPreview(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setResult(null);
    setConfirmed(false);
    // A failed preview must not leave the previous one executable.
    setPreview(null);
    setPreviewCategories(null);
    setSelected({});
    setBusy(true);
    try {
      const next = await previewCleanupDirectory(root);
      setPreview(next);
      setPreviewCategories(next.categories);
      const nextSelected: Record<string, boolean> = {};
      for (const category of next.categories) {
        if (!category.deletable) {
          continue;
        }
        for (const file of category.files) {
          nextSelected[file.path] = true;
        }
      }
      setSelected(nextSelected);
    } catch (reason: unknown) {
      setError(
        isAppError(reason)
          ? reason
          : { code: "IPC_ERROR", message: messages.cleanup.previewError, details: null },
      );
    } finally {
      setBusy(false);
    }
  }

  async function onExecute() {
    if (!preview || busy) {
      return;
    }
    setError(null);
    setBusy(true);
    const confirmedPaths = Object.entries(selected)
      .filter(([, checked]) => checked)
      .map(([path]) => path);
    try {
      const next = await executeCleanupPreview(preview.id, confirmedPaths, confirmed);
      setResult(next);
      setPreview(null);
      setConfirmed(false);
    } catch (reason: unknown) {
      setError(toAppError(reason, messages.common.actionError));
    } finally {
      setBusy(false);
    }
  }

  const selectedCount = Object.values(selected).filter(Boolean).length;

  return (
    <>
      <PageHeader
        title={messages.cleanup.title}
        description={messages.cleanup.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <form className="panel form-grid" onSubmit={onPreview}>
        <div className="field">
          <label htmlFor="cleanup-root">{messages.common.directoryPath}</label>
          <input
            id="cleanup-root"
            value={root}
            onChange={(event) => {
              setRoot(event.target.value);
              setPreview(null);
              setConfirmed(false);
            }}
            placeholder={messages.common.pathPlaceholder}
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            {messages.cleanup.preview}
          </button>
        </div>
      </form>
      <section className="panel" style={{ marginTop: 16 }}>
        {categories.every((category) => category.fileCount === 0) && !preview ? (
          <EmptyState detail={messages.cleanup.emptyDetail} />
        ) : null}
        <ul className="note-list">
          {categories.map((category) => (
            <li key={category.id}>
              {t(messages.cleanup.categoryLine, {
                label: category.label,
                count: category.fileCount,
                bytes: category.totalBytes,
                location: category.location
                  ? t(messages.cleanup.location, { path: category.location })
                  : "",
                consequence: category.consequence,
                limitation: category.limitation ? ` ${category.limitation}` : "",
              })}
              {category.files.length > 0 ? (
                <ul>
                  {category.files.map((file) => (
                    <li key={file.path}>
                      {category.deletable ? (
                        <label>
                          <input
                            type="checkbox"
                            checked={selected[file.path] === true}
                            onChange={(event) =>
                              setSelected((current) => ({
                                ...current,
                                [file.path]: event.target.checked,
                              }))
                            }
                          />{" "}
                          {file.path} ({file.sizeBytes} bytes)
                        </label>
                      ) : (
                        <span>
                          {file.path} ({file.sizeBytes} bytes)
                        </span>
                      )}
                    </li>
                  ))}
                </ul>
              ) : null}
            </li>
          ))}
        </ul>
        {preview ? (
          <div className="actions" style={{ marginTop: 16, flexWrap: "wrap" }}>
            <label>
              <input
                type="checkbox"
                checked={confirmed}
                onChange={(event) => setConfirmed(event.target.checked)}
              />{" "}
              {messages.cleanup.confirmDelete}
            </label>
            <button
              className="button"
              type="button"
              disabled={busy || !confirmed || selectedCount === 0}
              onClick={onExecute}
            >
              {messages.cleanup.deleteSelected}
            </button>
          </div>
        ) : null}
        {result ? (
          <p className="status-text">
            {t(messages.cleanup.resultLine, {
              deleted: result.filesDeleted,
              bytes: result.bytesFreed,
              failed: result.filesFailed,
            })}
          </p>
        ) : null}
      </section>
    </>
  );
}
