import { useEffect, useState } from "react";
import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";
import { useLocale } from "../../i18n/LocaleContext";
import { getSystemOverview } from "../../services/ipc";
import type { AppError, SystemOverview } from "../../types/ipc";
import { isAppError } from "../../types/ipc";

export function DashboardPage() {
  const { messages, t } = useLocale();
  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const metrics = [
    messages.dashboard.metricComputer,
    messages.dashboard.metricProtection,
    messages.dashboard.metricLastScan,
    messages.dashboard.metricDetections,
    messages.dashboard.metricDisk,
    messages.dashboard.metricApps,
    messages.dashboard.metricCleanable,
    messages.dashboard.metricLoad,
  ] as const;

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
                  message: messages.dashboard.loadError,
                  details: null,
                },
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, [messages.dashboard.loadError]);

  return (
    <>
      <PageHeader
        title={messages.dashboard.title}
        description={messages.dashboard.description}
      />
      {error ? (
        <div className="error-banner" role="alert">
          {error.message}
        </div>
      ) : null}
      <div className="metric-grid">
        {metrics.map((label) => (
          <article className="metric" key={label}>
            <div className="metric-label">{label}</div>
            <div className="metric-value">
              {metricValue(label, overview, messages, t)}
            </div>
          </article>
        ))}
      </div>
      <div style={{ marginTop: 16 }}>
        {!overview || overview.dataStatus === "notCollected" ? (
          <EmptyState detail={messages.dashboard.emptyDetail} />
        ) : (
          <p className="muted">{messages.dashboard.emptyDetail}</p>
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

function metricValue(
  label: string,
  overview: SystemOverview | null,
  messages: ReturnType<typeof useLocale>["messages"],
  t: ReturnType<typeof useLocale>["t"],
): string {
  if (!overview) {
    return messages.dashboard.statusUnavailable;
  }
  if (label === messages.dashboard.metricComputer) {
    return overview.dataStatus === "partial"
      ? messages.dashboard.statusPartial
      : messages.dashboard.statusUnavailable;
  }
  if (label === messages.dashboard.metricProtection) {
    return messages.dashboard.statusUnavailable;
  }
  if (label === messages.dashboard.metricLastScan && overview.lastScan) {
    return t(messages.dashboard.lastScanLine, {
      status: overview.lastScan.status,
      checked: overview.lastScan.filesChecked,
      skipped: overview.lastScan.filesSkipped,
    });
  }
  if (label === messages.dashboard.metricDetections && overview.threatCount !== null) {
    return t(messages.dashboard.detectionsLine, { count: overview.threatCount });
  }
  if (label === messages.dashboard.metricDisk && overview.drives.length > 0) {
    return overview.drives
      .map((drive) =>
        t(messages.dashboard.diskLine, {
          name: drive.name,
          free: drive.freeBytes,
          total: drive.totalBytes,
        }),
      )
      .join("; ");
  }
  if (label === messages.dashboard.metricLoad && overview.loadLabel) {
    return overview.loadLabel;
  }
  return messages.dashboard.statusUnavailable;
}
