import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function DiskAnalyzerPage() {
  return (
    <>
      <PageHeader
        title="Disk Analyzer"
        description="Drive lists, folder trees, and application grouping will come from a real filesystem walk. File Intelligence stays inside this section."
      />
      <EmptyState detail="Disk enumeration is not implemented yet. This page does not show placeholder drive sizes or folder totals." />
    </>
  );
}
