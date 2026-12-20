import { useEffect, useState, type FormEvent } from "react";
import { PageHeader } from "../../components/PageHeader";
import { getSettings, updateSettings } from "../../services/ipc";
import { isAppError, type AppError, type AppSettings, type LoadMode } from "../../types/ipc";

const LOAD_MODES: LoadMode[] = ["low", "balanced", "performance"];

export function SettingsPage() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string>("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getSettings()
      .then((value) => {
        if (!cancelled) {
          setSettings(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled) {
          setError(
            isAppError(reason)
              ? reason
              : {
                  code: "IPC_ERROR",
                  message: "Settings could not be loaded.",
                  details: null,
                },
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!settings) {
      return;
    }
    setSaving(true);
    setStatus("");
    setError(null);
    try {
      const saved = await updateSettings(settings);
      setSettings(saved);
      setStatus("Settings saved to the local database.");
    } catch (reason: unknown) {
      setError(
        isAppError(reason)
          ? reason
          : {
              code: "IPC_ERROR",
              message: "Settings could not be saved.",
              details: null,
            },
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <PageHeader
        title="Settings"
        description="These values are stored in the local SQLite database. Store advertising, donations, updates, and signing are not configured."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      {settings ? (
        <form className="panel form-grid" onSubmit={onSubmit}>
          <div className="field">
            <label htmlFor="load-mode">Load mode</label>
            <select
              id="load-mode"
              value={settings.loadMode}
              onChange={(event) =>
                setSettings({
                  ...settings,
                  loadMode: event.target.value as LoadMode,
                })
              }
            >
              {LOAD_MODES.map((mode) => (
                <option key={mode} value={mode}>
                  {mode}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="history-session-limit">History session limit</label>
            <input
              id="history-session-limit"
              type="number"
              min={1}
              max={10000}
              value={settings.historySessionLimit}
              onChange={(event) =>
                setSettings({
                  ...settings,
                  historySessionLimit: Number(event.target.value),
                })
              }
            />
          </div>
          <div className="field">
            <label htmlFor="history-max-age">History maximum age, days</label>
            <input
              id="history-max-age"
              type="number"
              min={1}
              max={3650}
              value={settings.historyMaxAgeDays}
              onChange={(event) =>
                setSettings({
                  ...settings,
                  historyMaxAgeDays: Number(event.target.value),
                })
              }
            />
          </div>
          <div className="field">
            <label htmlFor="hide-store">Hide store block</label>
            <select
              id="hide-store"
              value={settings.hideStoreBlock ? "true" : "false"}
              onChange={(event) =>
                setSettings({
                  ...settings,
                  hideStoreBlock: event.target.value === "true",
                })
              }
            >
              <option value="true">Hidden</option>
              <option value="false">Allowed when a shop URL exists</option>
            </select>
          </div>
          <div className="actions">
            <button className="button" type="submit" disabled={saving}>
              Save settings
            </button>
            {status ? <span className="status-text">{status}</span> : null}
          </div>
        </form>
      ) : error ? null : (
        <p className="muted">Loading settings…</p>
      )}
    </>
  );
}
