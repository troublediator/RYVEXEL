import { useEffect, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import {
  getApplicationInventory,
  listApplicationResiduals,
  refreshApplicationInventory,
} from "../../services/ipc";
import {
  isAppError,
  toAppError,
  type AppError,
  type ApplicationInventory,
  type ResidualListing,
} from "../../types/ipc";

export function ApplicationManagerPage() {
  const { messages, t } = useLocale();
  const [inventory, setInventory] = useState<ApplicationInventory | null>(null);
  const [residuals, setResiduals] = useState<ResidualListing | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  useEffect(() => {
    let cancelled = false;
    getApplicationInventory()
      .then((value) => {
        if (!cancelled) {
          setInventory(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled && isAppError(reason)) {
          setError(reason);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const [busy, setBusy] = useState(false);

  async function onRefresh() {
    setError(null);
    setBusy(true);
    try {
      setInventory(await refreshApplicationInventory());
      // Refreshing replaces the stored ids.
      setResiduals(null);
    } catch (reason: unknown) {
      setError(toAppError(reason, messages.common.actionError));
    } finally {
      setBusy(false);
    }
  }

  async function onResiduals(appId: string) {
    setError(null);
    try {
      setResiduals(await listApplicationResiduals(appId));
    } catch (reason: unknown) {
      setError(toAppError(reason, messages.common.actionError));
    }
  }

  return (
    <>
      <PageHeader title={messages.apps.title} description={messages.apps.description} />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      {inventory ? (
        <section className="panel">
          <p className="muted">{inventory.hostLabel}</p>
          <ul className="note-list">
            {inventory.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          <div className="actions">
            <button
              className="button"
              type="button"
              onClick={onRefresh}
              disabled={busy || !inventory.uninstallSourcesAvailable}
            >
              {messages.apps.readUninstall}
            </button>
          </div>
          {inventory.apps.length === 0 ? (
            <EmptyState detail={messages.apps.emptyApps} />
          ) : (
            <ul className="note-list">
              {inventory.apps.map((app) => (
                <li key={app.id}>
                  {t(messages.apps.appLine, {
                    name: app.name,
                    publisher: app.publisher ? `, ${app.publisher}` : "",
                    version: app.version ? `, ${app.version}` : "",
                    source: app.source,
                    location: app.installLocation
                      ? ` Location ${app.installLocation}.`
                      : messages.apps.noInstallLocation,
                  })}
                  <button
                    className="button secondary"
                    type="button"
                    onClick={() => onResiduals(app.id)}
                  >
                    {messages.apps.listResiduals}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : error ? null : (
        <EmptyState detail={messages.apps.loadingDetail} />
      )}
      {residuals ? (
        <section className="panel" style={{ marginTop: 16 }}>
          <h2>{t(messages.apps.residualsTitle, { name: residuals.appName })}</h2>
          <ul className="note-list">
            {residuals.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {residuals.paths.length === 0 ? (
            <p className="muted">{messages.apps.noResiduals}</p>
          ) : (
            <ul className="note-list">
              {residuals.paths.map((path) => (
                <li key={path}>{path}</li>
              ))}
            </ul>
          )}
        </section>
      ) : null}
    </>
  );
}
