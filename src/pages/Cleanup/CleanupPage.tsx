import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import {
  executeCleanupPreview,
  getCleanupCategories,
  previewCleanupDirectory,
} from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type CleanupCategoryPreview,
  type CleanupPreview,
  type CleanupResult,
} from "../../types/ipc";

const EMPTY_CATEGORIES: CleanupCategoryPreview[] = [
  emptyCategory("temporary_files", "Temporary Files", "Removes files whose names end in .tmp or .temp."),
  emptyCategory(
    "browser_cache",
    "Browser Cache",
    "Removes cache files under a browser cache folder that was actually found.",
  ),
  emptyCategory(
    "application_cache",
    "Application Cache",
    "Removes files under a cache folder that was actually found.",
  ),
  emptyCategory("logs", "Logs", "Removes files whose names end in .log."),
  {
    ...emptyCategory("recycle_bin", "Recycle Bin", "This build does not empty the recycle bin."),
    limitation: "Recycle Bin cleanup needs the documented Windows APIs and is not performed here.",
    deletable: false,
  },
  emptyCategory(
    "old_installers",
    "Old Installers",
    "Removes installer files whose names end in .msi or .msix.",
  ),
  emptyCategory("crash_dumps", "Crash Dumps", "Removes files whose names end in .dmp or .mdmp."),
  {
    ...emptyCategory(
      "temporary_update_files",
      "Temporary Update Files",
      "System update files are not deleted by this application.",
    ),
    limitation: "Temporary update files stay listed as not deleted by this application.",
    deletable: false,
  },
];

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
  const [root, setRoot] = useState("");
  const [categories, setCategories] = useState<CleanupCategoryPreview[]>(EMPTY_CATEGORIES);
  const [preview, setPreview] = useState<CleanupPreview | null>(null);
  const [result, setResult] = useState<CleanupResult | null>(null);
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getCleanupCategories()
      .then((value) => {
        if (!cancelled && value.length > 0) {
          setCategories(value);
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
    setBusy(true);
    try {
      const next = await previewCleanupDirectory(root);
      setPreview(next);
      setCategories(next.categories);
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
          : { code: "IPC_ERROR", message: "Cleanup preview could not run.", details: null },
      );
    } finally {
      setBusy(false);
    }
  }

  async function onExecute() {
    if (!preview) {
      return;
    }
    setError(null);
    const confirmedPaths = Object.entries(selected)
      .filter(([, checked]) => checked)
      .map(([path]) => path);
    try {
      const next = await executeCleanupPreview(preview.id, confirmedPaths, confirmed);
      setResult(next);
    } catch (reason: unknown) {
      if (isAppError(reason)) {
        setError(reason);
      }
    }
  }

  const selectedCount = Object.values(selected).filter(Boolean).length;

  return (
    <>
      <PageHeader
        title="Cleanup"
        description="Cleanup shows a preview first: count, size, location, category, and consequence. Deletion uses only confirmed paths."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <form className="panel form-grid" onSubmit={onPreview}>
        <div className="field">
          <label htmlFor="cleanup-root">Directory path</label>
          <input
            id="cleanup-root"
            value={root}
            onChange={(event) => setRoot(event.target.value)}
            placeholder="/absolute/path"
            autoComplete="off"
          />
        </div>
        <div className="actions">
          <button className="button" type="submit" disabled={busy || root.trim() === ""}>
            Preview directory
          </button>
        </div>
      </form>
      <section className="panel" style={{ marginTop: 16 }}>
        {categories.every((category) => category.fileCount === 0) && !preview ? (
          <EmptyState detail="Categories stay empty until a real directory preview finds files. No junk sizes are estimated." />
        ) : null}
        <ul className="note-list">
          {categories.map((category) => (
            <li key={category.id}>
              {category.label}: {category.fileCount} files, {category.totalBytes} bytes
              {category.location ? `, location ${category.location}` : ""}. {category.consequence}
              {category.limitation ? ` ${category.limitation}` : ""}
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
              I confirm deletion of the selected preview paths
            </label>
            <button
              className="button"
              type="button"
              disabled={!confirmed || selectedCount === 0}
              onClick={onExecute}
            >
              Delete selected paths
            </button>
          </div>
        ) : null}
        {result ? (
          <p className="status-text">
            Deleted {result.filesDeleted} files, {result.bytesFreed} bytes. Failed{" "}
            {result.filesFailed}.
          </p>
        ) : null}
      </section>
    </>
  );
}
