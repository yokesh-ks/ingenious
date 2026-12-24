/** A page that is not rebuilt yet: it names the screen and its params. */
export function Placeholder({ title, params }: { title: string; params?: Record<string, string> }) {
  return (
    <section className="flex flex-col gap-2 p-8" data-testid="placeholder">
      <h1 className="text-[length:var(--text-lg)] font-medium">{title}</h1>
      {params && Object.keys(params).length > 0 && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 text-sm text-ink-muted">
          {Object.entries(params).map(([key, value]) => (
            <div key={key} className="contents">
              <dt>{key}</dt>
              <dd className="font-mono">{value}</dd>
            </div>
          ))}
        </dl>
      )}
    </section>
  );
}
