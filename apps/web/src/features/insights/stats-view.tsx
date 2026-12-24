import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts";
import { DataTable, dataColumns } from "@/components/data-table";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  type ChartConfig,
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart";
import { Skeleton } from "@/components/ui/skeleton";
import { useHost } from "@/host";
import { number, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { SessionStats } from "@/protocol";
import type { LiveSession } from "../session/use-live-session";
import {
  buildStats,
  cacheHit,
  contextTokens,
  formatMs,
  formatTokens,
  type StepStat,
  stepTiming,
  type TurnStat,
  turnTotals,
} from "./model";
import { useFullLog } from "./use-full-log";

const tokenChart = {
  cached: { label: t("trajectory.recordInspector.cached"), color: "var(--chart-2)" },
  input: { label: t("trajectory.recordInspector.input"), color: "var(--chart-1)" },
  output: { label: t("trajectory.recordInspector.output"), color: "var(--chart-4)" },
} satisfies ChartConfig;

const timeChart = {
  model: { label: t("stats.column.modelTime"), color: "var(--chart-1)" },
  tool: { label: t("stats.column.toolTime"), color: "var(--chart-3)" },
} satisfies ChartConfig;

type TurnRow = TurnStat & ReturnType<typeof turnTotals> & { id: string };
type StepRow = StepStat & ReturnType<typeof stepTiming> & { id: string };

const percent = (share: number | null) =>
  share === null ? "—" : `${number(Math.round(share * 100))}%`;

function stateLabel(state: TurnStat["state"]): string {
  switch (state) {
    case "completed":
      return t("web.stats.completed");
    case "running":
      return t("stats.statisticsView.running");
    case "interrupted":
      return t("stats.statisticsView.interrupted");
    case "failed":
      return t("stats.statisticsView.failed");
  }
}

const turnColumns = dataColumns<TurnRow>();
const turnColumnList = [
  turnColumns.accessor("turn", {
    header: t("stats.column.turnStep"),
    cell: (c) => t("stats.statisticsView.turnNumber", { turn: number(c.getValue()) }),
  }),
  turnColumns.accessor((r) => r.trigger ?? "", {
    id: "trigger",
    header: t("stats.column.trigger"),
    cell: (c) => <span className="block max-w-72 truncate">{c.getValue()}</span>,
  }),
  turnColumns.accessor("state", {
    header: t("trajectory.recordInspector.status"),
    cell: (c) => (
      <span
        className={cn(
          c.getValue() === "failed" && "text-fault",
          c.getValue() === "running" && "text-live",
        )}
      >
        {stateLabel(c.getValue())}
      </span>
    ),
  }),
  turnColumns.accessor((r) => r.steps.length, { id: "steps", header: t("web.stats.steps") }),
  turnColumns.accessor("tools", { header: t("stats.column.execution") }),
  turnColumns.accessor((r) => (r.usage ? r.usage.output : 0), {
    id: "output",
    header: t("stats.column.output"),
    cell: (c) => formatTokens(c.getValue(), number),
  }),
  turnColumns.accessor((r) => r.modelMs ?? 0, {
    id: "model",
    header: t("stats.column.modelTime"),
    cell: (c) => formatMs(c.row.original.modelMs, number),
  }),
  turnColumns.accessor((r) => r.toolMs ?? 0, {
    id: "tool",
    header: t("stats.column.toolTime"),
    cell: (c) => formatMs(c.row.original.toolMs, number),
  }),
  turnColumns.accessor((r) => r.totalMs ?? 0, {
    id: "total",
    header: t("stats.column.totalTime"),
    cell: (c) => formatMs(c.row.original.totalMs, number),
  }),
];

const stepColumns = dataColumns<StepRow>();
const stepColumnList = [
  stepColumns.accessor("step", {
    header: t("stats.column.turnStep"),
    cell: (c) => t("stats.statisticsView.stepNumber", { step: number(c.getValue()) }),
  }),
  stepColumns.accessor(
    (r) =>
      r.tools.length > 0
        ? r.tools.map((tool) => (tool.hint ? `${tool.name} ${tool.hint}` : tool.name)).join(", ")
        : (r.answer ?? ""),
    {
      id: "execution",
      header: t("stats.column.execution"),
      cell: (c) => <span className="block max-w-96 truncate">{c.getValue()}</span>,
    },
  ),
  stepColumns.accessor((r) => (r.usage ? contextTokens(r.usage) : 0), {
    id: "context",
    header: t("stats.column.context"),
    cell: (c) => formatTokens(c.getValue(), number),
  }),
  stepColumns.accessor((r) => r.usage?.output ?? 0, {
    id: "output",
    header: t("stats.column.output"),
    cell: (c) => formatTokens(c.getValue(), number),
  }),
  stepColumns.accessor((r) => cacheHit(r.usage) ?? -1, {
    id: "cache",
    header: t("stats.column.cacheHit"),
    cell: (c) => {
      const hit = cacheHit(c.row.original.usage);
      return <span className={cn(hit !== null && hit < 0.5 && "text-decide")}>{percent(hit)}</span>;
    },
  }),
  stepColumns.accessor((r) => r.firstTokenMs ?? 0, {
    id: "first",
    header: t("stats.column.firstToken"),
    cell: (c) => formatMs(c.row.original.firstTokenMs, number),
  }),
  stepColumns.accessor((r) => r.tps ?? 0, {
    id: "tps",
    header: t("stats.column.outputSpeed"),
    cell: (c) => (c.row.original.tps === null ? "—" : number(c.row.original.tps, 1)),
  }),
  stepColumns.accessor((r) => r.totalMs ?? 0, {
    id: "total",
    header: t("stats.column.totalTime"),
    cell: (c) => formatMs(c.row.original.totalMs, number),
  }),
];

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-xs text-ink-muted">{label}</span>
      <span className="text-lg font-medium tabular-nums">{value}</span>
    </div>
  );
}

function Totals({ sessionId }: { sessionId: string }) {
  const host = useHost();
  const stats = useQuery({
    queryKey: ["session-stats", sessionId],
    queryFn: () => host.get<SessionStats>(`/api/sessions/${encodeURIComponent(sessionId)}/stats`),
  });
  if (stats.isPending) return <Skeleton className="h-16 w-full" />;
  const s = stats.data;
  if (!s) return null;
  const tokens = contextTokens(s.usage) + s.usage.output;
  return (
    <section
      aria-label={t("stats.statisticsView.wholeSessionTotal")}
      className="grid grid-cols-2 gap-4 sm:grid-cols-6"
    >
      <Figure label={t("web.stats.turns")} value={number(s.turns)} />
      <Figure label={t("web.stats.steps")} value={number(s.steps)} />
      <Figure label={t("web.stats.tokens")} value={formatTokens(tokens, number)} />
      <Figure label={t("stats.column.modelTime")} value={formatMs(s.model_ms, number)} />
      <Figure label={t("stats.column.toolTime")} value={formatMs(s.tool_ms, number)} />
      <Figure
        label={t("web.stats.cost")}
        value={s.estimated_cost === null ? "—" : `$${number(s.estimated_cost / 1_000_000, 2)}`}
      />
    </section>
  );
}

/** The Statistics tab: session totals, tokens and time per turn as charts, and every turn and step in tables. */
export function StatsView({ session }: { session: LiveSession }) {
  const log = useFullLog(session);
  const turns = useMemo(() => buildStats(log.events), [log.events]);
  const rows = useMemo<TurnRow[]>(
    () => turns.map((turn) => ({ ...turn, ...turnTotals(turn), id: String(turn.turn) })),
    [turns],
  );
  const [picked, setPicked] = useState<number | null>(null);
  const selected = rows.find((r) => r.turn === picked) ?? null;
  const steps = useMemo<StepRow[]>(
    () =>
      selected
        ? selected.steps.map((s) => ({ ...s, ...stepTiming(s), id: `${s.turn}:${s.step}` }))
        : [],
    [selected],
  );
  const tokenData = rows.map((r) => ({
    turn: number(r.turn),
    cached: r.usage?.cache_read ?? 0,
    input: r.usage ? r.usage.input + r.usage.cache_write : 0,
    output: r.usage?.output ?? 0,
  }));
  const timeData = rows.map((r) => ({
    turn: number(r.turn),
    model: (r.modelMs ?? 0) / 1000,
    tool: (r.toolMs ?? 0) / 1000,
  }));

  if (log.loading && rows.length === 0) {
    return (
      <div role="status" aria-label={t("web.stats.loading")} className="flex flex-col gap-4 p-4">
        <Skeleton className="h-16 w-full" />
        <Skeleton className="h-56 w-full" />
      </div>
    );
  }
  if (rows.length === 0) {
    return (
      <p className="grid flex-1 place-items-center px-6 text-center text-sm text-ink-muted">
        {t("stats.statisticsView.noTurnsYetStatisticsAppear")}
      </p>
    );
  }
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-auto p-4">
      <Totals sessionId={session.sessionId} />
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">{t("web.stats.tokensPerTurn")}</CardTitle>
          </CardHeader>
          <CardContent>
            <ChartContainer config={tokenChart} className="h-52 w-full">
              <BarChart data={tokenData} accessibilityLayer>
                <CartesianGrid vertical={false} />
                <XAxis dataKey="turn" tickLine={false} axisLine={false} />
                <YAxis
                  tickLine={false}
                  axisLine={false}
                  width={48}
                  tickFormatter={(v: number) => formatTokens(v, number)}
                />
                <ChartTooltip content={<ChartTooltipContent />} />
                <ChartLegend content={<ChartLegendContent />} />
                <Bar dataKey="cached" stackId="tokens" fill="var(--color-cached)" />
                <Bar dataKey="input" stackId="tokens" fill="var(--color-input)" />
                <Bar
                  dataKey="output"
                  stackId="tokens"
                  fill="var(--color-output)"
                  radius={[3, 3, 0, 0]}
                />
              </BarChart>
            </ChartContainer>
          </CardContent>
        </Card>
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">{t("web.stats.timePerTurn")}</CardTitle>
          </CardHeader>
          <CardContent>
            <ChartContainer config={timeChart} className="h-52 w-full">
              <BarChart data={timeData} accessibilityLayer>
                <CartesianGrid vertical={false} />
                <XAxis dataKey="turn" tickLine={false} axisLine={false} />
                <YAxis
                  tickLine={false}
                  axisLine={false}
                  width={40}
                  tickFormatter={(v: number) => formatMs(v * 1000, number)}
                />
                <ChartTooltip content={<ChartTooltipContent />} />
                <ChartLegend content={<ChartLegendContent />} />
                <Bar dataKey="model" stackId="time" fill="var(--color-model)" />
                <Bar dataKey="tool" stackId="time" fill="var(--color-tool)" radius={[3, 3, 0, 0]} />
              </BarChart>
            </ChartContainer>
          </CardContent>
        </Card>
      </div>
      <DataTable
        data={rows}
        columns={turnColumnList}
        getRowId={(r) => r.id}
        label={t("stats.statisticsView.statistics")}
        onRowClick={(row) => setPicked((now) => (now === row.turn ? null : row.turn))}
        pageSizes={[25, 50, 100]}
      />
      {selected && (
        <section
          aria-label={t("stats.statisticsView.turnNumber", { turn: number(selected.turn) })}
          className="flex flex-col gap-2"
        >
          <h3 className="text-sm font-medium">
            {t("stats.statisticsView.turnNumber", { turn: number(selected.turn) })}
          </h3>
          <DataTable
            data={steps}
            columns={stepColumnList}
            getRowId={(r) => r.id}
            label={t("stats.statisticsView.turnNumber", { turn: number(selected.turn) })}
            pageSizes={[50]}
          />
        </section>
      )}
    </div>
  );
}
