import { useMemo, useState } from "react";
import { CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts";
import { DataTable, dataColumns } from "@/components/data-table";
import {
  type ChartConfig,
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { date, money, number, t, tn } from "@/i18n";
import type { UsageDay, UsageHistory, UsageModel, UsagePeriod, UsagePeriodKind } from "@/protocol";
import { accountTitle, balanceName, meterName, periodName } from "./labels";

const PERIODS: UsagePeriodKind[] = ["today", "yesterday", "week", "month"];
const COLORS = [
  "var(--chart-1)",
  "var(--chart-2)",
  "var(--chart-3)",
  "var(--chart-4)",
  "var(--chart-5)",
];

export function changeText(start: number, end: number, currency: string): string {
  const moved = end - start;
  if (moved > 0) return t("usage.history.increase", { amount: money(moved, currency) });
  if (moved < 0) return t("usage.history.decrease", { amount: money(-moved, currency) });
  return t("usage.history.unchanged");
}

/** Each meter's highest reading per day, oldest first, for the last `days` days. */
export function trend(days: UsageDay[], last: number) {
  const recent = days.toSorted((a, b) => a.from - b.from).slice(-last);
  const labels = [...new Set(recent.flatMap((d) => d.meters.map((m) => m.label)))];
  const rows = recent.map((d) => {
    const row: Record<string, number | string | null> = { date: date(d.from) };
    for (const label of labels)
      row[label] = d.meters.find((m) => m.label === label)?.percent ?? null;
    return row;
  });
  return { labels, rows };
}

const modelColumns = dataColumns<UsageModel>();
const models = [
  modelColumns.accessor("model", { header: t("usage.history.column.model") }),
  modelColumns.accessor((m) => m.tokens ?? -1, {
    id: "tokens",
    header: t("usage.history.column.tokens"),
    cell: (c) => (c.row.original.tokens === null ? "—" : number(c.row.original.tokens)),
  }),
  modelColumns.accessor((m) => m.requests ?? -1, {
    id: "requests",
    header: t("usage.history.column.requests"),
    cell: (c) => (c.row.original.requests === null ? "—" : number(c.row.original.requests)),
  }),
  modelColumns.accessor((m) => m.spent ?? -1, {
    id: "spent",
    header: t("usage.history.column.spent"),
    cell: (c) =>
      c.row.original.spent === null
        ? "—"
        : money(c.row.original.spent, c.row.original.currency ?? "USD"),
  }),
];

function Figures({ period }: { period: UsagePeriod }) {
  if (period.readings === 0)
    return <p className="text-sm text-ink-muted">{t("usage.history.noReadings")}</p>;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-x-3 text-sm text-ink-muted">
        <span>{t("usage.history.fromTo", { start: date(period.from), end: date(period.to) })}</span>
        <span>{tn("usage.history.readings", period.readings)}</span>
        {period.requests !== null && (
          <span>
            {tn("usage.history.requests", period.requests, { count: number(period.requests) })}
          </span>
        )}
        {period.tokens !== null && (
          <span>{tn("usage.history.tokens", period.tokens, { count: number(period.tokens) })}</span>
        )}
      </div>
      {!period.complete && <p className="text-xs text-ink-faint">{t("usage.history.partial")}</p>}
      {period.balances.length > 0 && (
        <dl className="grid grid-cols-[1fr_auto_auto] gap-x-3 gap-y-1 text-sm">
          {period.balances.map((b) => (
            <div key={`${b.label}-${b.currency}`} className="contents">
              <dt className="text-ink-muted">{balanceName(b.label)}</dt>
              <dd className="tabular-nums text-ink-muted">{money(b.end, b.currency)}</dd>
              <dd className="text-right tabular-nums">{changeText(b.start, b.end, b.currency)}</dd>
            </div>
          ))}
        </dl>
      )}
      <h4 className="text-xs font-medium text-ink-muted">{t("usage.history.models")}</h4>
      {period.models.length === 0 ? (
        <p className="text-xs text-ink-faint">{t("usage.history.noModels")}</p>
      ) : (
        <DataTable
          data={period.models}
          columns={models}
          getRowId={(m) => m.model}
          label={t("usage.history.models")}
          pageSizes={[10, 25]}
        />
      )}
    </div>
  );
}

function Trend({ name, days }: { name: string; days: UsageDay[] }) {
  const [range, setRange] = useState("7");
  const last = Number(range);
  const { labels, rows } = useMemo(() => trend(days, last), [days, last]);
  const config = Object.fromEntries(
    labels.map((l, i) => [l, { label: meterName(l), color: COLORS[i % COLORS.length] }]),
  ) satisfies ChartConfig;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <span className="flex-1 text-xs font-medium text-ink-muted">{t("usage.trend.title")}</span>
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          value={range}
          onValueChange={(v) => v && setRange(v)}
          aria-label={t("usage.trend.range")}
        >
          <ToggleGroupItem value="7">{t("usage.trend.week")}</ToggleGroupItem>
          <ToggleGroupItem value="30">{t("usage.trend.month")}</ToggleGroupItem>
        </ToggleGroup>
      </div>
      {rows.length === 0 || labels.length === 0 ? (
        <p className="text-xs text-ink-faint">{t("usage.trend.noData")}</p>
      ) : (
        <ChartContainer
          config={config}
          className="h-44 w-full"
          aria-label={tn("usage.trend.chart", rows.length, { name })}
        >
          <LineChart data={rows} accessibilityLayer>
            <CartesianGrid vertical={false} />
            <XAxis dataKey="date" tickLine={false} axisLine={false} minTickGap={16} />
            <YAxis domain={[0, 100]} tickLine={false} axisLine={false} width={32} />
            <ChartTooltip content={<ChartTooltipContent />} />
            {labels.length > 1 && <ChartLegend content={<ChartLegendContent />} />}
            {labels.map((l) => (
              <Line
                key={l}
                dataKey={l}
                type="monotone"
                stroke={`var(--color-${l})`}
                strokeWidth={2}
                dot={false}
                connectNulls
              />
            ))}
          </LineChart>
        </ChartContainer>
      )}
    </div>
  );
}

/** Stored readings by period and day, per account. */
export function History({ history }: { history: UsageHistory[] }) {
  const [kind, setKind] = useState<UsagePeriodKind>("today");
  return (
    <section aria-label={t("usage.history.title")} className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="flex-1 font-medium">{t("usage.history.title")}</h2>
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          value={kind}
          onValueChange={(v) => v && setKind(v as UsagePeriodKind)}
          aria-label={t("usage.history.periods")}
        >
          {PERIODS.map((p) => (
            <ToggleGroupItem key={p} value={p}>
              {periodName(p)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </div>
      {history.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("usage.history.empty")}</p>
      ) : (
        <div className="grid gap-3 xl:grid-cols-2">
          {history.map((account) => {
            const name = accountTitle(account.provider_name, account.account);
            const period = account.periods.find((p) => p.kind === kind);
            return (
              <article
                key={`${account.provider}/${account.account}`}
                aria-label={name}
                className="flex flex-col gap-3 rounded-lg border border-line p-4"
              >
                <h3 className="text-sm font-medium">{name}</h3>
                {period ? (
                  <Figures period={period} />
                ) : (
                  <p className="text-sm text-ink-muted">{t("usage.history.noReadings")}</p>
                )}
                <Trend name={name} days={account.days} />
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}
