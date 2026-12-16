import { DatabaseIcon, GaugeIcon } from "lucide-react";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { useSessionStats } from "@/features/stats/hooks/use-session-stats";
import { t } from "@/i18n";
import {
  cacheHitPercent,
  contextPercent,
  formatCost,
  formatTokens,
  formatTps,
  totalTokens,
} from "../model/format";
import UsageBreakdown from "./UsageBreakdown";

/**
 * The line under the composer: turns and steps with output speed, tokens
 * with the cache hit (each bucket on hover), and how much of the context
 * the last request used. A provider that reports no usage shows that, not
 * zero tokens. The estimated cost shows only when every price the usage
 * needs is known. Without a known context window the session is never
 * compacted automatically, and the line says so.
 * Totals come from the server's fold of the whole log, reloaded whenever
 * `refreshKey` changes (a step settles or a turn ends).
 */
export default function SessionMetrics({
  sessionId,
  refreshKey,
}: {
  sessionId: string;
  refreshKey: string;
}) {
  const stats = useSessionStats(sessionId, refreshKey);

  if (!stats || stats.steps === 0) return null;
  const speed =
    stats.decode_ms > 0
      ? t("chat.sessionMetrics.speed", {
          tps: formatTps(stats.decode_tokens / (stats.decode_ms / 1000)),
        })
      : null;
  const total = totalTokens(stats.usage);
  const hit = cacheHitPercent(stats.usage);
  const unreported = stats.steps - stats.usage_steps;
  const context = contextPercent(stats.last_context_tokens, stats.context_window);

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label={t("chat.sessionMetrics.sessionMetrics")}
      className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1 text-xs text-muted-foreground tabular-nums"
    >
      <span className="flex items-center gap-1">
        <GaugeIcon aria-hidden className="size-3.5" />
        {t("chat.sessionMetrics.turnsSteps", { turns: stats.turns, steps: stats.steps })}
        {speed && t("chat.sessionMetrics.part", { part: speed })}
      </span>
      {stats.usage_steps === 0 ? (
        <span className="flex items-center gap-1">
          <DatabaseIcon aria-hidden className="size-3.5" />
          {t("chat.sessionMetrics.usageNotReported")}
        </span>
      ) : (
        <TooltipProvider>
          <Tooltip>
            <TooltipTrigger asChild>
              <button type="button" className="flex items-center gap-1 hover:text-foreground">
                <DatabaseIcon aria-hidden className="size-3.5" />
                {t("chat.sessionMetrics.tok", { value: formatTokens(total) })}
                {hit !== null && t("chat.sessionMetrics.cacheHit", { hit })}
              </button>
            </TooltipTrigger>
            <TooltipContent>
              <UsageBreakdown usage={stats.usage} />
              {unreported > 0 && (
                <p className="mt-1">
                  {t("chat.sessionMetrics.usageNotReportedForOf", {
                    unreported,
                    steps: stats.steps,
                  })}
                </p>
              )}
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
      )}
      {stats.estimated_cost !== null && (
        <span title={t("chat.sessionMetrics.estimatedFromTheModelS")}>
          {t("chat.sessionMetrics.estCost", { value: formatCost(stats.estimated_cost) })}
        </span>
      )}
      {stats.context_window === null && (
        <span title={t("chat.sessionMetrics.useCompactToSummariseThe")}>
          {t("chat.sessionMetrics.contextLimitUnknownNoAuto")}
        </span>
      ) : (
        <TooltipProvider>
          <Tooltip>
            <TooltipTrigger asChild>
              <button type="button" className="flex items-center gap-1 hover:text-foreground">
                <DatabaseIcon aria-hidden className="size-3.5" />
                {`${formatTokens(total)} tok`}
                {hit !== null && ` · Cache hit ${hit}%`}
              </button>
            </TooltipTrigger>
            <TooltipContent>
              <UsageBreakdown usage={stats.usage} />
              {unreported > 0 && (
                <p className="mt-1">{`Usage not reported for ${unreported} of ${stats.steps} steps`}</p>
              )}
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
      )}
      {context !== null && (
        <span className="flex items-center gap-1">
          <meter
            className="sr-only"
            aria-label={t("chat.sessionMetrics.ofContextUsed", { context })}
            value={context}
            min={0}
            max={100}
          />
          <ContextRing percent={context} />
          <span aria-hidden>{context}%</span>
        </span>
      )}
    </div>
  );
}

/** A small ring filled to `percent`. */
function ContextRing({ percent }: { percent: number }) {
  const radius = 5;
  const circumference = 2 * Math.PI * radius;
  return (
    <svg aria-hidden viewBox="0 0 14 14" className="size-3.5 -rotate-90">
      <circle
        cx="7"
        cy="7"
        r={radius}
        fill="none"
        stroke="currentColor"
        strokeOpacity={0.25}
        strokeWidth="2"
      />
      <circle
        cx="7"
        cy="7"
        r={radius}
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeDasharray={`${(Math.min(percent, 100) / 100) * circumference} ${circumference}`}
      />
    </svg>
  );
}
