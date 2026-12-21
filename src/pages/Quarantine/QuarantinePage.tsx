import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import {
  deleteQuarantineItem,
  listQuarantineItems,
  quarantineSelectedFile,
  restoreQuarantineItem,
  verifyQuarantineItem,
} from "../../services/ipc";
import { isAppError, type AppError, type QuarantineItem } from "../../types/ipc";

export function QuarantinePage() {
  const { messages, t } = useLocale();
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
          : {
              code: "IPC_ERROR",
              message: messages.quarantine.quarantineError,
              details: null,
            },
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
        title={messages.quarantine.title}
        description={messages.quarantine.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <form className="panel form-grid" onSubmit={onQuarantine}>
        <div className="field">
          <label htmlFor="quarantine-path">{messages.quarantine.filePath}</label>
          <input
            id="quarantine-path"
            value={path}
            onChange={(event) => setPath(event.target.value)}
            placeholder="/absolute/path/file"
            autoComplete="off"
          />
        </div>
        <div className="field">
          <label htmlFor="quarantine-reason">{messages.quarantine.reason}</label>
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
          {messages.quarantine.confirmQuarantine}
        </label>
        <div className="actions">
          <button
            className="button"
            type="submit"
            disabled={
              busy || path.trim() === "" || reason.trim() === "" || !confirmQuarantine
            }
          >
            {messages.quarantine.quarantineFile}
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
          <EmptyState detail={messages.quarantine.emptyDetail} />
        ) : (
          <section className="panel">
            {storePath ? (
              <p className="muted">
                {t(messages.quarantine.storeDir, { path: storePath })}
              </p>
            ) : null}
            <ul className="note-list">
              {items.map((item) => (
                <li key={item.id}>
                  <div>
                    {t(messages.quarantine.itemLine, {
                      path: item.originalPath,
                      reason: item.reason,
                      hash: item.sha256,
                      status: item.status,
                      time: item.quarantinedAt,
                    })}
                  </div>
                  <p className="muted path-cell">
                    {t(messages.quarantine.storedCopy, { path: item.storedPath })}
                  </p>
                  <p className="muted">
                    {t(messages.quarantine.originalRemoved, {
                      removed: item.originalRemoved ? messages.yes : messages.no,
                      isolated: item.isolationComplete ? messages.yes : messages.no,
                    })}
                  </p>
                  {!item.isolationComplete ? (
                    <p className="muted">{messages.quarantine.isolationIncomplete}</p>
                  ) : null}
                  {item.status === "quarantined" || item.status === "integrity_failed" ? (
                    <div className="actions" style={{ marginTop: 8, flexWrap: "wrap" }}>
                      <button
                        className="button secondary"
                        type="button"
                        onClick={() => onVerify(item)}
                      >
                        {messages.quarantine.checkIntegrity}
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
                            {messages.quarantine.confirmRestore}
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
                            {messages.quarantine.confirmOverwrite}
                          </label>
                          <button
                            className="button secondary"
                            type="button"
                            disabled={confirmRestore[item.id] !== true}
                            onClick={() => onRestore(item)}
                          >
                            {messages.quarantine.restore}
                          </button>
                        </>
                      ) : (
                        <p className="muted">{messages.quarantine.restoreBlocked}</p>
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
                        {messages.quarantine.confirmDelete}
                      </label>
                      <button
                        className="button secondary"
                        type="button"
                        disabled={confirmDelete[item.id] !== true}
                        onClick={() => onDelete(item)}
                      >
                        {messages.quarantine.deletePermanently}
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
