import { EmptyState } from "../../components/EmptyState";
import { PageHeader } from "../../components/PageHeader";

export function ApplicationManagerPage() {
  return (
    <>
      <PageHeader
        title="Application Manager"
        description="Installed applications will be read from Windows uninstall records and package APIs."
      />
      <EmptyState detail="Application inventory is not implemented yet. This page does not list sample programs." />
    </>
  );
}
