import { useState } from "react";
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  type ChartConfig,
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { date, t, tn } from "@/i18n";
import { useMetrics } from "./api";

/** A duration in the largest unit that fits: minutes, hours or days. */
export function durationText(ms: number | null): string {
  if (ms === null) return t("reviewer.metrics.none");
  const minutes = Math.round(ms / 60_000);
  if (minutes < 60) return tn("reviewer.metrics.minutes", minutes);
  const hours = Math.round(ms / 3_600_000);
  if (hours < 48) return tn("reviewer.metrics.hours", hours);
  return tn("reviewer.metrics.days", Math.round(ms / 86_400_000));
}

const WEEKS = [4, 8, 12, 26];
const hoursChart = {
  hours: { label: t("reviewer.metrics.median"), color: "var(--chart-1)" },
} satisfies ChartConfig;
const findingsChart = {
  raised: { label: t("reviewer.metrics.raised"), color: "var(--chart-4)" },
  fixed: { label: t("reviewer.metrics.fixedSeries"), color: "var(--chart-2)" },
} satisfies ChartConfig;

/** Time to the first review, time to merge and findings fixed, week by week. */
export function Metrics() {
  const [weeks, setWeeks] = useState(8);
  const metrics = useMetrics(weeks);
  const data = metrics.data;
  const rows = (data?.weeks ?? []).map((w) => ({
    week: date(Number(w.start)),
    first: w.first_review_ms === null ? 0 : Number(w.first_review_ms) / 3_600_000,
    merge: w.merge_ms === null ? 0 : Number(w.merge_ms) / 3_600_000,
    raised: w.findings_raised,
    fixed: w.findings_fixed,
  }));
  const empty =
    !data || (data.first_reviews === 0 && data.merged === 0 && data.findings_raised === 0);
  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex items-center gap-3">
        <p className="flex-1 text-sm text-ink-muted">{t("reviewer.metrics.about")}</p>
        <Select value={String(weeks)} onValueChange={(v) => setWeeks(Number(v))}>
          <SelectTrigger size="sm" aria-label={t("reviewer.metrics.range")} className="w-36">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {WEEKS.map((w) => (
              <SelectItem key={w} value={String(w)}>
                {tn("reviewer.metrics.weeks", w)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {data && empty ? (
        <div className="flex flex-col gap-1">
          <h3 className="font-medium">{t("reviewer.metrics.empty")}</h3>
          <p className="text-sm text-ink-muted">{t("reviewer.metrics.emptyAbout")}</p>
        </div>
      ) : (
        data && (
          <>
            <div className="grid gap-3 sm:grid-cols-3">
              <Card>
                <CardHeader>
                  <CardTitle className="text-sm">{t("reviewer.metrics.firstReview")}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-1">
                  <span className="text-2xl font-medium">
                    {durationText(
                      data.first_review_ms === null ? null : Number(data.first_review_ms),
                    )}
                  </span>
                  <span className="text-xs text-ink-muted">
                    {tn("reviewer.metrics.pulls", data.first_reviews)}
                  </span>
                </CardContent>
              </Card>
              <Card>
                <CardHeader>
                  <CardTitle className="text-sm">{t("reviewer.metrics.merge")}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-1">
                  <span className="text-2xl font-medium">
                    {durationText(data.merge_ms === null ? null : Number(data.merge_ms))}
                  </span>
                  <span className="text-xs text-ink-muted">
                    {tn("reviewer.metrics.merged", data.merged)}
                  </span>
                </CardContent>
              </Card>
              <Card>
                <CardHeader>
                  <CardTitle className="text-sm">{t("reviewer.metrics.fixed")}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-1">
                  <span className="text-2xl font-medium">
                    {t("reviewer.metrics.fixedOf", {
                      fixed: String(data.findings_fixed),
                      raised: String(data.findings_raised),
                    })}
                  </span>
                  <span className="text-xs text-ink-muted">{t("reviewer.metrics.fixedAbout")}</span>
                </CardContent>
              </Card>
            </div>
            <div className="grid gap-3 lg:grid-cols-2">
              {(
                [
                  ["first", t("reviewer.metrics.firstReviewTrend")],
                  ["merge", t("reviewer.metrics.mergeTrend")],
                ] as const
              ).map(([key, title]) => (
                <Card key={key}>
                  <CardHeader>
                    <CardTitle className="text-sm">{title}</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <ChartContainer
                      config={hoursChart}
                      className="h-48 w-full"
                      aria-label={t("reviewer.metrics.chart", { title })}
                    >
                      <BarChart
                        data={rows.map((r) => ({ week: r.week, hours: r[key] }))}
                        accessibilityLayer
                      >
                        <CartesianGrid vertical={false} />
                        <XAxis dataKey="week" tickLine={false} axisLine={false} minTickGap={16} />
                        <YAxis tickLine={false} axisLine={false} width={32} />
                        <ChartTooltip content={<ChartTooltipContent />} />
                        <Bar dataKey="hours" fill="var(--color-hours)" radius={3} />
                      </BarChart>
                    </ChartContainer>
                  </CardContent>
                </Card>
              ))}
              <Card className="lg:col-span-2">
                <CardHeader>
                  <CardTitle className="text-sm">{t("reviewer.metrics.findingsTrend")}</CardTitle>
                </CardHeader>
                <CardContent>
                  <ChartContainer
                    config={findingsChart}
                    className="h-48 w-full"
                    aria-label={t("reviewer.metrics.chart", {
                      title: t("reviewer.metrics.findingsTrend"),
                    })}
                  >
                    <BarChart data={rows} accessibilityLayer>
                      <CartesianGrid vertical={false} />
                      <XAxis dataKey="week" tickLine={false} axisLine={false} minTickGap={16} />
                      <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={32} />
                      <ChartTooltip content={<ChartTooltipContent />} />
                      <ChartLegend content={<ChartLegendContent />} />
                      <Bar dataKey="raised" fill="var(--color-raised)" radius={3} />
                      <Bar dataKey="fixed" fill="var(--color-fixed)" radius={3} />
                    </BarChart>
                  </ChartContainer>
                </CardContent>
              </Card>
            </div>
          </>
        )
      )}
    </div>
  );
}
