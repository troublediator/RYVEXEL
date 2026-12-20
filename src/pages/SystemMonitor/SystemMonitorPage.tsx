import { useEffect, useMemo, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { getSystemMonitor } from "../../services/ipc";
import { isAppError, type AppError, type SystemMonitorSnapshot } from "../../types/ipc";

const TABS = [
  { id: "processes", label: "Processes" },
  { id: "startup", label: "Startup" },
  { id: "services", label: "Services" },
  { id: "tasks", label: "Scheduled Tasks" },
  { id: "network", label: "Network Activity" },
] as const;

export function SystemMonitorPage() {
  const [snapshot, setSnapshot] = useState<SystemMonitorSnapshot | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [tab, setTab] = useState<(typeof TABS)[number]["id"]>("processes");
  const [query, setQuery] = useState("");

  useEffect(() => {
    let cancelled = false;
    getSystemMonitor()
      .then((value) => {
        if (!cancelled) {
          setSnapshot(value);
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

  const processes = useMemo(() => {
    if (!snapshot) {
      return [];
    }
    const needle = query.trim().toLowerCase();
    if (!needle) {
      return snapshot.processes;
    }
    return snapshot.processes.filter(
      (process) =>
        process.name.toLowerCase().includes(needle) || String(process.pid).includes(needle),
    );
  }, [query, snapshot]);

  return (
    <>
      <PageHeader
        title="System Monitor"
        description="Process rows come from this host when the backend can read them. Windows process, service, startup, scheduled-task, and network sources stay unavailable until documented Windows APIs are used."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <div className="actions" style={{ marginBottom: 12, flexWrap: "wrap" }}>
        {TABS.map((item) => (
          <button
            key={item.id}
            className={tab === item.id ? "button" : "button secondary"}
            type="button"
            onClick={() => setTab(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>
      {snapshot ? (
        <section className="panel">
          <p className="muted">{snapshot.hostLabel}. This page does not stop processes.</p>
          <ul className="note-list">
            {snapshot.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {tab === "processes" ? (
            <>
              <div className="field" style={{ marginTop: 12, maxWidth: 360 }}>
                <label htmlFor="process-search">Search processes</label>
                <input
                  id="process-search"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </div>
              {snapshot.processSource !== "available" ? (
                <p className="muted">
                  Process list is unavailable on this host. No sample processes are shown.
                </p>
              ) : processes.length === 0 ? (
                <p className="muted">No processes matched the current search.</p>
              ) : (
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>PID</th>
                        <th>Name</th>
                        <th>Parent</th>
                        <th>Memory</th>
                        <th>Path</th>
                        <th>CPU</th>
                      </tr>
                    </thead>
                    <tbody>
                      {processes.map((process) => (
                        <tr key={process.pid}>
                          <td>{process.pid}</td>
                          <td>{process.name}</td>
                          <td>{process.parentPid ?? "not available"}</td>
                          <td>
                            {process.memoryBytes === null
                              ? "not available"
                              : `${process.memoryBytes} bytes`}
                          </td>
                          <td className="path-cell">
                            {process.executablePath ?? "not available"}
                          </td>
                          <td>not measured</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </>
          ) : (
            <UnavailablePanel snapshot={snapshot} tab={tab} />
          )}
        </section>
      ) : (
        <EmptyState detail="System monitoring has not been loaded. This page does not show sample processes or load figures." />
      )}
    </>
  );
}

function UnavailablePanel({
  snapshot,
  tab,
}: {
  snapshot: SystemMonitorSnapshot;
  tab: "startup" | "services" | "tasks" | "network";
}) {
  const source =
    tab === "startup"
      ? snapshot.startup
      : tab === "services"
        ? snapshot.services
        : tab === "tasks"
          ? snapshot.scheduledTasks
          : snapshot.network;
  return (
    <div>
      <p className="muted">{source.status}</p>
      {source.rows.length === 0 ? (
        <p className="muted">No rows are listed for this source.</p>
      ) : null}
    </div>
  );
}
