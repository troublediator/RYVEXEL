import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function QuarantinePage() {
  return (
    <>
      <PageHeader
        title="Quarantine"
        description="Quarantine will copy a file, verify its hash, and only then remove the original."
      />
      <EmptyState detail="Quarantine is not implemented yet. This page does not list sample items and cannot restore or delete files." />
    </>
  );
}
