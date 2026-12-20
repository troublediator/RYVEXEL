type EmptyStateProps = {
  title?: string;
  detail: string;
};

export function EmptyState({
  title = "Data is not available yet",
  detail,
}: EmptyStateProps) {
  return (
    <section className="panel empty-state" data-testid="empty-state">
      <h2>{title}</h2>
      <p>{detail}</p>
    </section>
  );
}
