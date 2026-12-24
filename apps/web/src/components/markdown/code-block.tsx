import { useQuery } from "@tanstack/react-query";
import { Check, Copy } from "lucide-react";
import { type CSSProperties, useState } from "react";
import { Button } from "@/components/ui/button";
import { useHost } from "@/host";
import { t } from "@/i18n";
import { usePlatform } from "@/platform";
import type { Highlighted } from "@/protocol";

/** Items with their place, which is their key: a highlighted block never reorders. */
function numbered<T>(items: T[]): Array<{ id: number; tokens: T }> {
  return items.map((tokens, id) => ({ id, tokens }));
}

/** Code longer than this stays plain, as the host colours no more. */
const MAX_CODE_BYTES = 256 * 1024;

/**
 * A fenced code block: coloured by the host (`/api/highlight`) for the light
 * and dark themes at once, plain while that loads or when the language is
 * unknown, with a copy button.
 */
export function CodeBlock({ code, lang }: { code: string; lang: string }) {
  const host = useHost();
  const platform = usePlatform();
  const [copied, setCopied] = useState(false);
  const colours = useQuery({
    queryKey: ["highlight", lang, code],
    queryFn: () => host.post<Highlighted>("/api/highlight", { code, lang }),
    enabled: Boolean(lang) && code.length <= MAX_CODE_BYTES,
    staleTime: Number.POSITIVE_INFINITY,
    retry: false,
  });
  const lines = colours.data?.lines;
  const copy = async () => {
    const done = await platform.copyText(code);
    if (done.available) {
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    }
  };
  return (
    <figure className="group/code relative my-2 overflow-hidden rounded-lg border border-line bg-surface-sunken">
      <figcaption className="flex h-8 items-center justify-between border-b border-line px-3 text-xs text-ink-muted">
        <span className="font-mono">{lang || t("web.markdown.code")}</span>
        <Button
          variant="ghost"
          size="icon"
          className="size-6"
          aria-label={copied ? t("web.markdown.copied") : t("web.markdown.copyCode")}
          onClick={() => void copy()}
        >
          {copied ? (
            <Check aria-hidden className="size-3.5 text-done" />
          ) : (
            <Copy aria-hidden className="size-3.5" />
          )}
        </Button>
      </figcaption>
      <pre className="overflow-x-auto px-3 py-2 font-mono text-[13px] leading-relaxed">
        <code data-highlighted={lines ? "" : undefined}>
          {lines
            ? numbered(lines).map(({ id, tokens }) => (
                <span key={id} className="block">
                  {tokens.length === 0
                    ? "\n"
                    : numbered(tokens).map(({ id: at, tokens: token }) => (
                        <span
                          key={at}
                          style={
                            { "--hl-light": token.light, "--hl-dark": token.dark } as CSSProperties
                          }
                          className={`text-(--hl-light) dark:text-(--hl-dark)${token.italic ? " italic" : ""}${token.bold ? " font-semibold" : ""}`}
                        >
                          {token.content}
                        </span>
                      ))}
                </span>
              ))
            : code}
        </code>
      </pre>
    </figure>
  );
}
