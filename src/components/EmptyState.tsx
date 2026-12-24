import { useLocale } from "../i18n/LocaleContext";

type EmptyStateProps = {
  title?: string;
  detail: string;
};

export function EmptyState({ title, detail }: EmptyStateProps) {
  const { messages } = useLocale();
  return (
    <section className="panel empty-state" data-testid="empty-state">
      <h2>{title ?? messages.emptyDefaultTitle}</h2>
      <p>{detail}</p>
    </section>
  );
}
