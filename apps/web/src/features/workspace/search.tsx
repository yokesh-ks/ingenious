import { useEffect, useState } from "react";
import { Input } from "@/components/ui/input";
import { VirtualList } from "@/components/virtual-list/virtual-list";
import { number, t } from "@/i18n";
import { useFileSearch } from "./api";

/** A search of the workspace's text; each match opens its file at the line. */
export function FileSearch({
  base,
  onOpen,
}: {
  base: string;
  onOpen: (path: string, line: number) => void;
}) {
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setQuery(text.trim()), 250);
    return () => clearTimeout(timer);
  }, [text]);
  const results = useFileSearch(base, query);
  const matches = results.data?.matches ?? [];
  const files = new Set(matches.map((m) => m.path)).size;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-col gap-1 border-b border-line p-2">
        <Input
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={t("workspace.search.placeholder")}
          aria-label={t("workspace.search.placeholder")}
          type="search"
        />
        <p role="status" className="px-1 text-xs text-ink-muted">
          {results.isFetching
            ? t("workspace.search.searching")
            : query && matches.length === 0
              ? t("workspace.search.none")
              : query
                ? t(
                    matches.length === 1
                      ? "workspace.search.summary.one"
                      : "workspace.search.summary.other",
                    {
                      count: number(matches.length),
                      files: number(files),
                    },
                  )
                : ""}
        </p>
        {results.data?.truncated && (
          <p className="px-1 text-xs text-ink-muted">{t("workspace.search.truncated")}</p>
        )}
      </div>
      <VirtualList
        items={matches}
        className="flex-1"
        label={t("workspace.tab.search")}
        estimateSize={44}
        getKey={(m) => `${m.repository ?? ""}:${m.path}:${m.line}`}
        renderItem={(m) => (
          <button
            type="button"
            onClick={() => onOpen(m.path, m.line)}
            className="flex w-full flex-col items-start gap-0.5 px-3 py-1.5 text-left hover:bg-surface-raised"
          >
            <span className="w-full truncate text-xs text-ink-muted">
              {m.repository ? `${m.repository}: ` : ""}
              {m.path}:{m.line}
            </span>
            <span className="w-full truncate font-mono text-xs">{m.text}</span>
          </button>
        )}
      />
    </div>
  );
}
