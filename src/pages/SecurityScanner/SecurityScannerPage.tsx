import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function SecurityScannerPage() {
  return (
    <>
      <PageHeader
        title="Security Scanner"
        description="Quick, Full, and Custom Scan will run in the Rust backend. No scan can be started from this Foundation build."
      />
      <EmptyState detail="The scanner is not implemented yet. This page does not show sample detections, and no local hash database or YARA rules are installed." />
    </>
  );
}
