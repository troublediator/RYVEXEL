import { useEffect, useState, type FormEvent } from "react";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import type { Locale } from "../../i18n/messages";
import { getSettings, updateSettings } from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type AppSettings,
  type LoadMode,
  type UiLanguage,
} from "../../types/ipc";

const LOAD_MODES: LoadMode[] = ["low", "balanced", "performance"];

export function SettingsPage() {
  const { messages, locale, setLocale } = useLocale();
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
          // Keep language control usable when the desktop backend is absent.
          setSettings({
            loadMode: "balanced",
            historySessionLimit: 50,
            historyMaxAgeDays: 90,
            hideStoreBlock: true,
            uiLanguage: locale,
          });
          setError(
            isAppError(reason)
              ? reason
              : {
                  code: "IPC_ERROR",
                  message: messages.settings.loadError,
                  details: null,
                },
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, [locale, messages.settings.loadError]);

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
      if (saved.uiLanguage !== locale) {
        await setLocale(saved.uiLanguage as Locale);
      }
      setStatus(messages.settings.saved);
    } catch (reason: unknown) {
      setError(
        isAppError(reason)
          ? reason
          : {
              code: "IPC_ERROR",
              message: messages.settings.saveError,
              details: null,
            },
      );
    } finally {
      setSaving(false);
    }
  }

  async function onLanguageChange(next: UiLanguage) {
    if (!settings) {
      return;
    }
    const previousError = error;
    setSettings({ ...settings, uiLanguage: next });
    try {
      await setLocale(next);
      if (previousError?.code !== "IPC_UNAVAILABLE") {
        const saved = await getSettings();
        setSettings(saved);
        setError(null);
      }
    } catch (reason: unknown) {
      setError(
        isAppError(reason)
          ? reason
          : {
              code: "IPC_ERROR",
              message: messages.settings.saveError,
              details: null,
            },
      );
    }
  }

  return (
    <>
      <PageHeader
        title={messages.settings.title}
        description={messages.settings.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      {settings ? (
        <form className="panel form-grid" onSubmit={onSubmit}>
          <div className="field">
            <label htmlFor="ui-language">{messages.settings.language}</label>
            <select
              id="ui-language"
              value={settings.uiLanguage}
              onChange={(event) => onLanguageChange(event.target.value as UiLanguage)}
              data-testid="settings-language"
            >
              <option value="ru">{messages.settings.languageRu}</option>
              <option value="en">{messages.settings.languageEn}</option>
            </select>
            <p className="muted">{messages.settings.languageHelp}</p>
          </div>
          {error?.code === "IPC_UNAVAILABLE" ? null : (
          <>
          <div className="field">
            <label htmlFor="load-mode">{messages.settings.loadMode}</label>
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
            <label htmlFor="history-session-limit">
              {messages.settings.historySessionLimit}
            </label>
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
            <label htmlFor="history-max-age">{messages.settings.historyMaxAge}</label>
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
            <label htmlFor="hide-store">{messages.settings.hideStore}</label>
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
              <option value="true">{messages.settings.hideStoreHidden}</option>
              <option value="false">{messages.settings.hideStoreAllowed}</option>
            </select>
          </div>
          <div className="actions">
            <button className="button" type="submit" disabled={saving}>
              {messages.settings.save}
            </button>
            {status ? <span className="status-text">{status}</span> : null}
          </div>
          </>
          )}
        </form>
      ) : error ? null : (
        <p className="muted">{messages.settings.loading}</p>
      )}
    </>
  );
}
