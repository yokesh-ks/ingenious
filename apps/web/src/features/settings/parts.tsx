import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** A titled block of one settings page. */
export function Block({
  title,
  about,
  children,
  className,
  label,
}: {
  title?: string;
  about?: ReactNode;
  children: ReactNode;
  className?: string;
  label?: string;
}) {
  return (
    <section
      aria-label={label ?? title}
      className={cn("flex flex-col gap-3 rounded-lg border border-line p-4", className)}
    >
      {title && <h3 className="font-medium">{title}</h3>}
      {about && <p className="text-sm text-ink-muted">{about}</p>}
      {children}
    </section>
  );
}

export function Saved({ show, text }: { show: boolean; text: string }) {
  return show ? (
    <span role="status" className="text-sm text-done">
      {text}
    </span>
  ) : null;
}

export function Problem({ error }: { error: { message: string } | string | null | undefined }) {
  if (!error) return null;
  return (
    <p role="alert" className="text-sm text-fault">
      {typeof error === "string" ? error : error.message}
    </p>
  );
}

export function Reading({ text }: { text: string }) {
  return (
    <p role="status" className="text-sm text-ink-muted">
      {text}
    </p>
  );
}

/** A text with `<code>…</code>` parts, drawn as inline code. */
export function WithCode({ text }: { text: string }) {
  const parts = text.split(/<code>(.*?)<\/code>/);
  return (
    <>
      {parts.map((part, i) =>
        i % 2 === 1 ? (
          // oxlint-disable-next-line no-array-index-key -- the parts of one fixed text
          <code key={`${i}-${part}`} className="rounded bg-surface-sunken px-1 font-mono text-xs">
            {part}
          </code>
        ) : (
          part
        ),
      )}
    </>
  );
}

/** Whole lines of a text area, trimmed, blank ones dropped. */
export const lines = (text: string) =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);
