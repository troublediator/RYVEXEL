import { useEffect, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import {
  getApplicationInventory,
  listApplicationResiduals,
  refreshApplicationInventory,
} from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type ApplicationInventory,
  type ResidualListing,
} from "../../types/ipc";

export function ApplicationManagerPage() {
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

  async function onRefresh() {
    setError(null);
    try {
      setInventory(await refreshApplicationInventory());
    } catch (reason: unknown) {
      if (isAppError(reason)) {
        setError(reason);
      }
    }
  }

  async function onResiduals(appId: string) {
    setError(null);
    try {
      setResiduals(await listApplicationResiduals(appId));
    } catch (reason: unknown) {
      if (isAppError(reason)) {
        setError(reason);
      }
    }
  }

  return (
    <>
      <PageHeader
        title="Application Manager"
        description="Installed applications are shown only from stored uninstall records. This page does not run an uninstaller."
      />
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
              disabled={!inventory.uninstallSourcesAvailable}
            >
              Read uninstall records
            </button>
          </div>
          {inventory.apps.length === 0 ? (
            <EmptyState detail="No installed applications are stored. This page does not list sample programs." />
          ) : (
            <ul className="note-list">
              {inventory.apps.map((app) => (
                <li key={app.id}>
                  {app.name}
                  {app.publisher ? `, ${app.publisher}` : ""}
                  {app.version ? `, ${app.version}` : ""}. Source {app.source}.
                  {app.installLocation ? ` Location ${app.installLocation}.` : " No install location."}
                  <button
                    className="button secondary"
                    type="button"
                    onClick={() => onResiduals(app.id)}
                  >
                    List residual paths
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : error ? null : (
        <EmptyState detail="Application inventory has not been loaded. No sample programs are shown." />
      )}
      {residuals ? (
        <section className="panel" style={{ marginTop: 16 }}>
          <h2>Residual paths for {residuals.appName}</h2>
          <ul className="note-list">
            {residuals.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {residuals.paths.length === 0 ? (
            <p className="muted">No residual paths were listed.</p>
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
