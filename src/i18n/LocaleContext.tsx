import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { getSettings, updateSettings } from "../services/ipc";
import { isAppError } from "../types/ipc";
import {
  catalogs,
  DEFAULT_LOCALE,
  formatMessage,
  isLocale,
  type Locale,
  type Messages,
} from "./messages";

type LocaleContextValue = {
  locale: Locale;
  messages: Messages;
  ready: boolean;
  setLocale: (locale: Locale) => Promise<void>;
  t: (template: string, vars?: Record<string, string | number>) => string;
};

const LocaleContext = createContext<LocaleContextValue | null>(null);

export function LocaleProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(DEFAULT_LOCALE);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getSettings()
      .then((settings) => {
        if (cancelled) {
          return;
        }
        if (isLocale(settings.uiLanguage)) {
          setLocaleState(settings.uiLanguage);
        }
        setReady(true);
      })
      .catch((reason: unknown) => {
        if (cancelled) {
          return;
        }
        // Keep the documented default when settings cannot be read yet.
        if (isAppError(reason) && reason.code === "IPC_UNAVAILABLE") {
          setReady(true);
          return;
        }
        setReady(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const setLocale = useCallback(async (next: Locale) => {
    setLocaleState(next);
    try {
      const saved = await updateSettings({ uiLanguage: next });
      if (isLocale(saved.uiLanguage)) {
        setLocaleState(saved.uiLanguage);
      }
    } catch (reason: unknown) {
      // Preview without Tauri can still switch the in-session UI.
      if (isAppError(reason) && reason.code === "IPC_UNAVAILABLE") {
        return;
      }
      setLocaleState(locale);
      throw reason;
    }
  }, [locale]);

  const messages = catalogs[locale];

  const t = useCallback(
    (template: string, vars?: Record<string, string | number>) =>
      formatMessage(template, vars),
    [],
  );

  const value = useMemo(
    () => ({
      locale,
      messages,
      ready,
      setLocale,
      t,
    }),
    [locale, messages, ready, setLocale, t],
  );

  // Wait for stored uiLanguage so the first paint matches the persisted locale
  // (default Russian only when nothing is stored yet).
  if (!ready) {
    return (
      <LocaleContext.Provider value={value}>
        <p className="muted" style={{ padding: 24 }}>
          {messages.common.loading}
        </p>
      </LocaleContext.Provider>
    );
  }

  return <LocaleContext.Provider value={value}>{children}</LocaleContext.Provider>;
}

export function useLocale(): LocaleContextValue {
  const value = useContext(LocaleContext);
  if (!value) {
    throw new Error("useLocale must be used within LocaleProvider");
  }
  return value;
}
