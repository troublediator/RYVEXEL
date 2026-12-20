import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function HistoryPage() {
  return (
    <>
      <PageHeader
        title="History"
        description="Scan, detection, cleanup, and quarantine history will be read from the local database."
      />
      <EmptyState detail="No history reader is implemented yet. An empty database is not displayed as a completed scan." />
    </>
  );
}
