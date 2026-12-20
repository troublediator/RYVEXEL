import { useEffect, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { getSystemOverview } from "../../services/ipc";
import type { AppError, SystemOverview } from "../../types/ipc";
import { isAppError } from "../../types/ipc";

const METRICS = [
  "Computer status",
  "Protection status",
  "Last scan",
  "Open detections",
  "Disk space",
  "Installed applications",
  "Cleanable space",
  "System load",
] as const;

export function DashboardPage() {
  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  useEffect(() => {
    let cancelled = false;
    getSystemOverview()
      .then((value) => {
        if (!cancelled) {
          setOverview(value);
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled) {
          setError(
            isAppError(reason)
              ? reason
              : {
                  code: "IPC_ERROR",
                  message: "Overview could not be loaded.",
                  details: null,
                },
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <>
      <PageHeader
        title="Dashboard"
        description="This page shows only values collected by the local backend. Foundation does not invent security scores, disk sizes, or threats."
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <div className="metric-grid">
        {METRICS.map((label) => (
          <article className="metric" key={label}>
            <div className="metric-label">{label}</div>
            <div className="metric-value">{metricValue(label, overview)}</div>
          </article>
        ))}
      </div>
      <div style={{ marginTop: 16 }}>
        <EmptyState detail="Drive sizes, installed applications, cleanup estimates, and protection status are still unavailable. Last scan appears only after a real directory walk is stored." />
      </div>
      {overview ? (
        <ul className="note-list">
          {overview.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      ) : null}
    </>
  );
}

function metricValue(label: (typeof METRICS)[number], overview: SystemOverview | null): string {
  if (label === "Last scan" && overview?.lastScan) {
    return `${overview.lastScan.status}: ${overview.lastScan.filesChecked} checked, ${overview.lastScan.filesSkipped} skipped`;
  }
  return "Data is not available yet";
}
