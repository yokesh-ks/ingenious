import { BarChart3, RotateCcw, Shrink } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { number, t } from "@/i18n";
import { useCompact } from "./composer/api";
import { useSessionStats, useUndo } from "./actions-api";
import { lastPrompt } from "./reducer";
import { toolName } from "./transcript/tools";
import type { LiveSession } from "./use-live-session";

/** Retry, compact and insights for the open session. */
export function RunPanel({ session }: { session: LiveSession }) {
  const [insights, setInsights] = useState(false);
  const undo = useUndo(session.sessionId);
  const compact = useCompact(session.sessionId);
  const stats = useSessionStats(session.sessionId, insights);
  const prompt = lastPrompt(session.state);
  const busy = session.state.running;
  const tools = toolCounts(session.state.items);
  const error = undo.error ?? compact.error;
  return (
    <div
      role="toolbar"
      aria-label={t("session.runPanel.label")}
      className="flex items-center gap-1"
    >
      {!busy && prompt && (
        <Button
          variant="ghost"
          size="sm"
          className="h-7 gap-1.5"
          title={t("session.runPanel.retryHint")}
          disabled={undo.isPending}
          onClick={() =>
            undo.mutate(undefined, { onSuccess: () => session.send({ text: prompt }) })
          }
        >
          <RotateCcw aria-hidden className="size-3.5" />
          {t("session.runPanel.retry")}
        </Button>
      )}
      {!busy && session.state.items.length > 0 && (
        <Button
          variant="ghost"
          size="sm"
          className="h-7 gap-1.5"
          title={t("session.runPanel.compactHint")}
          disabled={compact.isPending}
          onClick={() => compact.mutate()}
        >
          <Shrink aria-hidden className="size-3.5" />
          {compact.isPending ? t("session.runPanel.compacting") : t("session.runPanel.compact")}
        </Button>
      )}
      <Popover open={insights} onOpenChange={setInsights}>
        <PopoverTrigger asChild>
          <Button variant="ghost" size="sm" className="h-7 gap-1.5">
            <BarChart3 aria-hidden className="size-3.5" />
            {t("session.runPanel.insights")}
          </Button>
        </PopoverTrigger>
        <PopoverContent align="end" className="w-72 text-sm">
          <p className="mb-1 font-medium">{t("session.runPanel.toolsUsed")}</p>
          {tools.length === 0 ? (
            <p className="text-ink-muted">{t("session.runPanel.noTools")}</p>
          ) : (
            <ul className="mb-3 flex flex-col gap-0.5">
              {tools.map(([name, count]) => (
                <li key={name} className="flex justify-between">
                  <span>{toolName(name)}</span>
                  <span className="text-ink-muted tabular-nums">{number(count)}</span>
                </li>
              ))}
            </ul>
          )}
          {stats.data ? (
            <div className="flex flex-col gap-0.5 border-t border-line pt-2 text-ink-muted">
              <p>
                {t("session.runPanel.tokens", {
                  count: number(
                    stats.data.usage.input + stats.data.usage.output + stats.data.usage.cache_read,
                  ),
                })}
              </p>
              <p>
                {t("session.runPanel.time", {
                  model: number(Math.round(stats.data.model_ms / 1000)),
                  tools: number(Math.round(stats.data.tool_ms / 1000)),
                })}
              </p>
            </div>
          ) : (
            stats.isPending && <p className="text-ink-muted">{t("session.runPanel.loading")}</p>
          )}
        </PopoverContent>
      </Popover>
      {error && (
        <p role="alert" className="text-xs text-fault">
          {error.message}
        </p>
      )}
    </div>
  );
}

/** The tools the agent called, by name, most used first. */
export function toolCounts(items: LiveSession["state"]["items"]): Array<[string, number]> {
  const counts = new Map<string, number>();
  for (const item of items)
    if (item.kind === "tool") counts.set(item.name, (counts.get(item.name) ?? 0) + 1);
  return [...counts].toSorted((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}
