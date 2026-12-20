import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function CleanupPage() {
  return (
    <>
      <PageHeader
        title="Cleanup"
        description="Cleanup will require a preview, a confirmed file list, and a second path check before any deletion."
      />
      <EmptyState detail="Cleanup is not implemented yet. This page does not offer a delete action and does not estimate reclaimable space." />
    </>
  );
}
