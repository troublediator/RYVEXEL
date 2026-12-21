import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import {
  deleteQuarantineItem,
  listQuarantineItems,
  quarantineSelectedFile,
  restoreQuarantineItem,
  verifyQuarantineItem,
} from "../../services/ipc";
import { isAppError, type AppError, type QuarantineItem } from "../../types/ipc";

export function QuarantinePage() {
  const [path, setPath] = useState("");
  const [reason, setReason] = useState("");
  const [confirmQuarantine, setConfirmQuarantine] = useState(false);
  const [items, setItems] = useState<QuarantineItem[]>([]);
  const [storePath, setStorePath] = useState("");
  const [notes, setNotes] = useState<string[]>([]);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmRestore, setConfirmRestore] = useState<Record<string, boolean>>({});
  const [confirmOverwrite, setConfirmOverwrite] = useState<Record<string, boolean>>({});
  const [confirmDelete, setConfirmDelete] = useState<Record<string, boolean>>({});

  async function refresh() {
    const list = await listQuarantineItems();
    setItems(list.items);
    setStorePath(list.storePath);
    setNotes(list.notes);
  }

  useEffect(() => {
    let cancelled = false;
    listQuarantineItems()
      .then((list) => {
        if (!cancelled) {
          setItems(list.items);
          setStorePath(list.storePath);
          setNotes(list.notes);
        }
      })
      .catch((reasonValue: unknown) => {
        if (!cancelled && isAppError(reasonValue) && reasonValue.code !== "IPC_UNAVAILABLE") {
          setError(reasonValue);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function onQuarantine(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await quarantineSelectedFile(path, reason, confirmQuarantine);
      setPath("");
      setReason("");
      setConfirmQuarantine(false);
      await refresh();
    } catch (reasonValue: unknown) {
      setError(
        isAppError(reasonValue)
          ? reasonValue
          : { code: "IPC_ERROR", message: "The file was not quarantined.", details: null },
      );
    } finally {
      setBusy(false);
    }
  }

  async function onVerify(item: QuarantineItem) {
    setError(null);
    try {
      await verifyQuarantineItem(item.id);
      await refresh();
    } catch (reasonValue: unknown) {
      if (isAppError(reasonValue)) {
        setError(reasonValue);
      }
      await refresh().catch(() => undefined);
    }
  }

  async function onRestore(item: QuarantineItem) {
    setError(null);
    try {
      await restoreQuarantineItem(
        item.id,
        confirmRestore[item.id] === true,
        confirmOverwrite[item.id] === true,
      );
      await refresh();
    } catch (reasonValue: unknown) {
      if (isAppError(reasonValue)) {
        setError(reasonValue);
      }
    }
  }

  async function onDelete(item: QuarantineItem) {
    setError(null);
    try {
      await deleteQuarantineItem(item.id, confirmDelete[item.id] === true);
      await refresh();
    } catch (reasonValue: unknown) {
      if (isAppError(reasonValue)) {
        setError(reasonValue);
      }
    }
  }

  return (
    <>
      <PageHeader
        title="Quarantine"
        description="Quarantine copies a file, verifies SHA-256, and removes the original only after the copy matches and you confirm."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <form className="panel form-grid" onSubmit={onQuarantine}>
        <div className="field">
          <label htmlFor="quarantine-path">File path</label>
          <input
            id="quarantine-path"
            value={path}
            onChange={(event) => setPath(event.target.value)}
            placeholder="/absolute/path/file"
            autoComplete="off"
          />
        </div>
        <div className="field">
          <label htmlFor="quarantine-reason">Reason</label>
          <input
            id="quarantine-reason"
            value={reason}
            onChange={(event) => setReason(event.target.value)}
            autoComplete="off"
          />
        </div>
        <label>
          <input
            type="checkbox"
            checked={confirmQuarantine}
            onChange={(event) => setConfirmQuarantine(event.target.checked)}
          />{" "}
          I confirm the original file may be removed after a verified quarantine copy exists
        </label>
        <div className="actions">
          <button
            className="button"
            type="submit"
            disabled={
              busy || path.trim() === "" || reason.trim() === "" || !confirmQuarantine
            }
          >
            Quarantine file
          </button>
        </div>
      </form>
      {notes.length > 0 ? (
        <ul className="note-list">
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      ) : null}
      <div style={{ marginTop: 16 }}>
        {items.length === 0 ? (
          <EmptyState detail="No files are in quarantine. This page does not list sample items." />
        ) : (
          <section className="panel">
            {storePath ? (
              <p className="muted">Quarantine store directory: {storePath}</p>
            ) : null}
            <ul className="note-list">
              {items.map((item) => (
                <li key={item.id}>
                  <div>
                    {item.originalPath} — {item.reason}. Hash {item.sha256}. Status {item.status}.
                    Time {item.quarantinedAt}.
                  </div>
                  <p className="muted path-cell">Stored copy: {item.storedPath}</p>
                  <p className="muted">
                    Original removed: {item.originalRemoved ? "yes" : "no"}. Isolation complete:{" "}
                    {item.isolationComplete ? "yes" : "no"}.
                  </p>
                  {!item.isolationComplete ? (
                    <p className="muted">
                      Isolation is not complete. The original file is still present.
                    </p>
                  ) : null}
                  {item.status === "quarantined" || item.status === "integrity_failed" ? (
                    <div className="actions" style={{ marginTop: 8, flexWrap: "wrap" }}>
                      <button
                        className="button secondary"
                        type="button"
                        onClick={() => onVerify(item)}
                      >
                        Check integrity
                      </button>
                      {item.status === "quarantined" ? (
                        <>
                          <label>
                            <input
                              type="checkbox"
                              checked={confirmRestore[item.id] === true}
                              onChange={(event) =>
                                setConfirmRestore((current) => ({
                                  ...current,
                                  [item.id]: event.target.checked,
                                }))
                              }
                            />{" "}
                            I confirm restore
                          </label>
                          <label>
                            <input
                              type="checkbox"
                              checked={confirmOverwrite[item.id] === true}
                              onChange={(event) =>
                                setConfirmOverwrite((current) => ({
                                  ...current,
                                  [item.id]: event.target.checked,
                                }))
                              }
                            />{" "}
                            I confirm overwrite if the original path is occupied
                          </label>
                          <button
                            className="button secondary"
                            type="button"
                            disabled={confirmRestore[item.id] !== true}
                            onClick={() => onRestore(item)}
                          >
                            Restore
                          </button>
                        </>
                      ) : (
                        <p className="muted">
                          Restore is blocked because the stored copy no longer matches the recorded hash.
                        </p>
                      )}
                      <label>
                        <input
                          type="checkbox"
                          checked={confirmDelete[item.id] === true}
                          onChange={(event) =>
                            setConfirmDelete((current) => ({
                              ...current,
                              [item.id]: event.target.checked,
                            }))
                          }
                        />{" "}
                        I confirm permanent deletion
                      </label>
                      <button
                        className="button secondary"
                        type="button"
                        disabled={confirmDelete[item.id] !== true}
                        onClick={() => onDelete(item)}
                      >
                        Delete permanently
                      </button>
                    </div>
                  ) : null}
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </>
  );
}
