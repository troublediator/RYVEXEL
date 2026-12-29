import { useEffect, useMemo, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import { getSystemMonitor } from "../../services/ipc";
import {
  isAppError,
  type AppError,
  type MonitorEntry,
  type MonitorSource,
  type SystemMonitorSnapshot,
} from "../../types/ipc";

export function SystemMonitorPage() {
  const { messages, t } = useLocale();
  const tabs = [
    { id: "processes" as const, label: messages.monitor.tabProcesses },
    { id: "startup" as const, label: messages.monitor.tabStartup },
    { id: "services" as const, label: messages.monitor.tabServices },
    { id: "tasks" as const, label: messages.monitor.tabTasks },
    { id: "network" as const, label: messages.monitor.tabNetwork },
  ];
  const [snapshot, setSnapshot] = useState<SystemMonitorSnapshot | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [tab, setTab] = useState<(typeof tabs)[number]["id"]>("processes");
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
        title={messages.monitor.title}
        description={messages.monitor.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <div className="actions" style={{ marginBottom: 12, flexWrap: "wrap" }}>
        {tabs.map((item) => (
          <button
            key={item.id}
            className={tab === item.id ? "button" : "button secondary"}
            type="button"
            aria-pressed={tab === item.id}
            onClick={() => setTab(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>
      {snapshot ? (
        <section className="panel">
          <p className="muted">
            {t(messages.monitor.hostNote, { host: snapshot.hostLabel })}
          </p>
          <ul className="note-list">
            {snapshot.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
          {tab === "processes" ? (
            <>
              <div className="field" style={{ marginTop: 12, maxWidth: 360 }}>
                <label htmlFor="process-search">{messages.monitor.searchProcesses}</label>
                <input
                  id="process-search"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </div>
              {snapshot.processSource !== "available" ? (
                <p className="muted">{messages.monitor.processesUnavailable}</p>
              ) : processes.length === 0 ? (
                <p className="muted">{messages.monitor.noProcessMatch}</p>
              ) : (
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>{messages.monitor.pid}</th>
                        <th>{messages.monitor.name}</th>
                        <th>{messages.monitor.parent}</th>
                        <th>{messages.monitor.memory}</th>
                        <th>{messages.monitor.path}</th>
                        <th>{messages.monitor.cpu}</th>
                        <th>{messages.monitor.started}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {processes.map((process) => (
                        <tr key={process.pid}>
                          <td>{process.pid}</td>
                          <td>{process.name}</td>
                          <td>{process.parentPid ?? messages.notAvailable}</td>
                          <td>
                            {process.memoryBytes === null
                              ? messages.notAvailable
                              : `${process.memoryBytes} bytes`}
                          </td>
                          <td className="path-cell">
                            {process.executablePath ?? messages.notAvailable}
                          </td>
                          <td>
                            {process.cpuPercent === null || process.cpuPercent === undefined
                              ? messages.monitor.notMeasured
                              : `${process.cpuPercent.toFixed(1)}%`}
                          </td>
                          <td>{process.startedAt ?? messages.notAvailable}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </>
          ) : (
            <SourcePanel
              source={
                tab === "startup"
                  ? snapshot.startup
                  : tab === "services"
                    ? snapshot.services
                    : tab === "tasks"
                      ? snapshot.scheduledTasks
                      : snapshot.network
              }
            />
          )}
        </section>
      ) : (
        <EmptyState detail={messages.monitor.emptyDetail} />
      )}
    </>
  );
}

function SourcePanel({ source }: { source: MonitorSource }) {
  const { messages } = useLocale();
  const [query, setQuery] = useState("");
  const entries = useMemo(() => filterEntries(source.entries, query), [query, source.entries]);
  return (
    <div>
      <p className="muted">{source.status}</p>
      {source.unavailable.length > 0 ? (
        <ul className="note-list">
          {source.unavailable.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      ) : null}
      <div className="field" style={{ marginTop: 12, maxWidth: 360 }}>
        <label htmlFor="source-search">{messages.monitor.searchRows}</label>
        <input
          id="source-search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </div>
      {entries.length === 0 ? (
        <p className="muted">{messages.monitor.noRows}</p>
      ) : (
        <div className="table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>{messages.monitor.name}</th>
                <th>{messages.monitor.source}</th>
                <th>{messages.monitor.path}</th>
                <th>{messages.monitor.detail}</th>
              </tr>
            </thead>
            <tbody>
              {entries.map((entry, index) => (
                <tr key={`${index}:${entry.source}:${entry.name}:${entry.detail ?? ""}`}>
                  <td>{entry.name}</td>
                  <td>{entry.source}</td>
                  <td className="path-cell">{entry.path ?? messages.notAvailable}</td>
                  <td>{entry.detail ?? messages.notAvailable}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function filterEntries(entries: MonitorEntry[], query: string): MonitorEntry[] {
  const needle = query.trim().toLowerCase();
  if (!needle) {
    return entries;
  }
  return entries.filter((entry) =>
    [entry.name, entry.source, entry.path ?? "", entry.detail ?? ""]
      .join(" ")
      .toLowerCase()
      .includes(needle),
  );
}
