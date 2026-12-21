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
        description="This page shows only values from stored scans or from this machine. It does not invent a security percentage."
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
        {!overview || overview.dataStatus === "notCollected" ? (
          <EmptyState detail="Protection status, installed applications, and cleanable space stay unavailable until those collections exist. No security percentage is shown." />
        ) : (
          <p className="muted">
            Protection status, installed applications, and cleanable space stay unavailable until
            those collections exist. No security percentage is shown.
          </p>
        )}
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
  if (!overview) {
    return "Data is not available yet";
  }
  if (label === "Computer status") {
    return overview.dataStatus === "partial"
      ? "Partial data from stored scans or this machine"
      : "Data is not available yet";
  }
  if (label === "Protection status") {
    return "Data is not available yet";
  }
  if (label === "Last scan" && overview.lastScan) {
    return `${overview.lastScan.status}: ${overview.lastScan.filesChecked} checked, ${overview.lastScan.filesSkipped} skipped`;
  }
  if (label === "Open detections" && overview.threatCount !== null) {
    return `${overview.threatCount} stored findings`;
  }
  if (label === "Disk space" && overview.drives.length > 0) {
    return overview.drives
      .map((drive) => `${drive.name}: ${drive.freeBytes} free of ${drive.totalBytes} bytes`)
      .join("; ");
  }
  if (label === "System load" && overview.loadLabel) {
    return overview.loadLabel;
  }
  return "Data is not available yet";
}
