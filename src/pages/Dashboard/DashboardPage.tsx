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
            <div className="metric-value">Data is not available yet</div>
          </article>
        ))}
      </div>
      <div style={{ marginTop: 16 }}>
        <EmptyState detail="Disk analysis, application inventory, scanning, and protection status are not implemented in this Foundation build. Last scan and detection counts stay empty until a real session exists in the local database." />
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
