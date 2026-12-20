import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function SystemMonitorPage() {
  return (
    <>
      <PageHeader
        title="System Monitor"
        description="Processes, startup items, services, scheduled tasks, and network activity will be read from the operating system."
      />
      <EmptyState detail="System monitoring is not implemented yet. This page does not show sample processes or load figures." />
    </>
  );
}
