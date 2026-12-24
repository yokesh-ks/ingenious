import { ArrowDown, ArrowUp, Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
import { Area, AreaChart, Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  type ChartConfig,
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { number, t } from "@/i18n";
import type {
  WorkAnalytics,
  WorkDashboard,
  WorkItemPriority,
  WorkItemState,
  WorkWidget,
  WorkWidgetKind,
} from "@/protocol";
import { useGroups } from "./api";
import { useAnalytics, useBurnup, useDashboards } from "./api-more";
import { priorityLabel, stateLabel } from "./labels";

const KINDS: WorkWidgetKind[] = ["count", "by_state", "by_priority", "trend", "burnup"];

function kindLabel(kind: WorkWidgetKind): string {
  switch (kind) {
    case "count":
      return t("work.dashboards.kind.count");
    case "by_state":
      return t("work.dashboards.kind.byState");
    case "by_priority":
      return t("work.dashboards.kind.byPriority");
    case "trend":
      return t("work.dashboards.kind.trend");
    case "burnup":
      return t("work.dashboards.kind.burnup");
  }
}

const bucketChart = {
  count: { label: t("work.dashboards.total"), color: "var(--chart-1)" },
} satisfies ChartConfig;
const trendChart = {
  created: { label: t("work.dashboards.created"), color: "var(--chart-1)" },
  completed: { label: t("work.dashboards.completed"), color: "var(--chart-2)" },
} satisfies ChartConfig;
const burnupChart = {
  scope: { label: t("work.dashboards.scope"), color: "var(--chart-3)" },
  done: { label: t("work.dashboards.done"), color: "var(--chart-2)" },
} satisfies ChartConfig;

function Buckets({
  data,
  label,
}: {
  data: Array<{ key: string; count: number }>;
  label: (key: string) => string;
}) {
  if (data.every((b) => b.count === 0))
    return <p className="text-sm text-ink-muted">{t("work.dashboards.nothingYet")}</p>;
  return (
    <ChartContainer config={bucketChart} className="h-44 w-full">
      <BarChart data={data.map((b) => ({ name: label(b.key), count: b.count }))} accessibilityLayer>
        <CartesianGrid vertical={false} />
        <XAxis dataKey="name" tickLine={false} axisLine={false} />
        <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={28} />
        <ChartTooltip content={<ChartTooltipContent />} />
        <Bar dataKey="count" fill="var(--color-count)" radius={3} />
      </BarChart>
    </ChartContainer>
  );
}

function Trend({ analytics }: { analytics: WorkAnalytics }) {
  const created = analytics.trend.reduce((n, p) => n + p.created, 0);
  const completed = analytics.trend.reduce((n, p) => n + p.completed, 0);
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-ink-muted">
        {t("work.dashboards.trendSummary", {
          created: number(created),
          completed: number(completed),
          days: number(analytics.trend.length),
        })}
      </p>
      <ChartContainer config={trendChart} className="h-44 w-full">
        <AreaChart data={analytics.trend} accessibilityLayer>
          <CartesianGrid vertical={false} />
          <XAxis dataKey="day" tickLine={false} axisLine={false} minTickGap={24} />
          <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={28} />
          <ChartTooltip content={<ChartTooltipContent />} />
          <Area
            dataKey="created"
            type="monotone"
            stroke="var(--color-created)"
            fill="var(--color-created)"
            fillOpacity={0.15}
          />
          <Area
            dataKey="completed"
            type="monotone"
            stroke="var(--color-completed)"
            fill="var(--color-completed)"
            fillOpacity={0.15}
          />
        </AreaChart>
      </ChartContainer>
    </div>
  );
}

function Burnup({ cycle }: { cycle: string | null }) {
  const burnup = useBurnup(cycle);
  if (!cycle) return <p className="text-sm text-ink-muted">{t("work.dashboards.chooseCycle")}</p>;
  const points = burnup.data?.points ?? [];
  const last = points.at(-1);
  if (!last) return <p className="text-sm text-ink-muted">{t("work.dashboards.nothingYet")}</p>;
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-ink-muted">
        {t("work.dashboards.burnupSummary", {
          done: number(last.done),
          scope: number(last.scope),
          day: last.day,
        })}
      </p>
      <ChartContainer config={burnupChart} className="h-44 w-full">
        <AreaChart data={points} accessibilityLayer>
          <CartesianGrid vertical={false} />
          <XAxis dataKey="day" tickLine={false} axisLine={false} minTickGap={24} />
          <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={28} />
          <ChartTooltip content={<ChartTooltipContent />} />
          <Area
            dataKey="scope"
            type="stepAfter"
            stroke="var(--color-scope)"
            fill="var(--color-scope)"
            fillOpacity={0.1}
          />
          <Area
            dataKey="done"
            type="stepAfter"
            stroke="var(--color-done)"
            fill="var(--color-done)"
            fillOpacity={0.2}
          />
        </AreaChart>
      </ChartContainer>
    </div>
  );
}

/** One widget's chart, from the live analytics (and a cycle's burn-up). */
export function WidgetBody({
  widget,
  analytics,
}: {
  widget: WorkWidget;
  analytics: WorkAnalytics | undefined;
}) {
  if (widget.kind === "burnup") return <Burnup cycle={widget.cycle_id} />;
  if (!analytics) return <p className="text-sm text-ink-muted">{t("work.milestones.reading")}</p>;
  switch (widget.kind) {
    case "count":
      return (
        <div className="flex gap-8">
          <div>
            <div className="text-2xl font-medium tabular-nums">{number(analytics.total)}</div>
            <div className="text-xs text-ink-muted">{t("work.dashboards.total")}</div>
          </div>
          <div>
            <div className="text-2xl font-medium tabular-nums">{number(analytics.open)}</div>
            <div className="text-xs text-ink-muted">{t("work.state.todo")}</div>
          </div>
        </div>
      );
    case "by_state":
      return <Buckets data={analytics.by_state} label={(k) => stateLabel(k as WorkItemState)} />;
    case "by_priority":
      return (
        <Buckets data={analytics.by_priority} label={(k) => priorityLabel(k as WorkItemPriority)} />
      );
    case "trend":
      return <Trend analytics={analytics} />;
  }
}

function Dashboard({ dashboard }: { dashboard: WorkDashboard }) {
  const dashboards = useDashboards();
  const analytics = useAnalytics(30);
  const cycles = useGroups("cycles");
  const [kind, setKind] = useState<WorkWidgetKind>("count");
  const [cycle, setCycle] = useState<string | null>(null);
  const save = (widgets: WorkWidget[]) =>
    dashboards.save.mutate({ id: dashboard.id, body: { name: dashboard.name, widgets } });
  const move = (index: number, by: -1 | 1) => {
    const next = [...dashboard.widgets];
    const other = index + by;
    if (other < 0 || other >= next.length) return;
    [next[index], next[other]] = [next[other] as WorkWidget, next[index] as WorkWidget];
    save(next);
  };
  const cycleList = cycles.list.data ?? [];
  return (
    <section aria-label={dashboard.name} className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <h2 className="flex-1 text-lg font-medium">{dashboard.name}</h2>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t("work.dashboards.delete", { name: dashboard.name })}
          onClick={() => dashboards.remove.mutate(dashboard.id)}
        >
          <Trash2 />
        </Button>
      </div>
      {dashboard.widgets.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("work.dashboards.noWidgets")}</p>
      ) : (
        <div className="grid gap-3 lg:grid-cols-2">
          {dashboard.widgets.map((widget, index) => {
            const name = kindLabel(widget.kind);
            return (
              <Card key={widget.id}>
                <CardHeader className="flex flex-row items-center gap-1">
                  <CardTitle className="flex-1 text-sm">{name}</CardTitle>
                  <Button
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t("work.dashboards.moveUp", { name })}
                    disabled={index === 0}
                    onClick={() => move(index, -1)}
                  >
                    <ArrowUp />
                  </Button>
                  <Button
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t("work.dashboards.moveDown", { name })}
                    disabled={index === dashboard.widgets.length - 1}
                    onClick={() => move(index, 1)}
                  >
                    <ArrowDown />
                  </Button>
                  <Button
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t("work.dashboards.remove", { name })}
                    onClick={() => save(dashboard.widgets.filter((w) => w.id !== widget.id))}
                  >
                    <X />
                  </Button>
                </CardHeader>
                <CardContent>
                  <WidgetBody widget={widget} analytics={analytics.data} />
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (kind === "burnup" && !cycle) return;
          save([
            ...dashboard.widgets,
            { id: crypto.randomUUID(), kind, cycle_id: kind === "burnup" ? cycle : null },
          ]);
        }}
      >
        <Select value={kind} onValueChange={(v) => setKind(v as WorkWidgetKind)}>
          <SelectTrigger size="sm" aria-label={t("work.dashboards.widgetKind")} className="w-48">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {kindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {kind === "burnup" &&
          (cycleList.length === 0 ? (
            <span className="text-sm text-ink-muted">{t("work.dashboards.noCycles")}</span>
          ) : (
            <Select value={cycle ?? undefined} onValueChange={setCycle}>
              <SelectTrigger size="sm" aria-label={t("work.dashboards.cycle")} className="w-48">
                <SelectValue placeholder={t("work.dashboards.chooseCycle")} />
              </SelectTrigger>
              <SelectContent>
                {cycleList.map((c) => (
                  <SelectItem key={c.id} value={c.id}>
                    {c.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ))}
        <Button size="sm" variant="outline" type="submit" className="gap-1.5">
          <Plus aria-hidden />
          {t("work.dashboards.addWidget")}
        </Button>
      </form>
    </section>
  );
}

/** Dashboards of widgets that chart live work data. */
export function DashboardsPage() {
  const dashboards = useDashboards();
  const [name, setName] = useState("");
  const list = dashboards.list.data ?? [];
  return (
    <div className="flex flex-col gap-6 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.dashboards.intro")}</p>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim())
            dashboards.create.mutate(
              { name: name.trim(), widgets: [] },
              { onSuccess: () => setName("") },
            );
        }}
      >
        <Input
          aria-label={t("work.dashboards.newDashboard")}
          placeholder={t("work.dashboards.newDashboard")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="h-8 w-56"
        />
        <Button size="sm" type="submit" className="gap-1.5" disabled={!name.trim()}>
          <Plus aria-hidden />
          {t("work.dashboards.add")}
        </Button>
      </form>
      {dashboards.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("work.milestones.reading")}
        </p>
      ) : list.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("work.dashboards.noDashboards")}</p>
      ) : (
        list.map((d) => <Dashboard key={d.id} dashboard={d} />)
      )}
    </div>
  );
}

const DAYS = [7, 14, 30, 90];

/** Counts of work items and the created-and-finished trend over chosen days. */
export function AnalyticsPage() {
  const [days, setDays] = useState(30);
  const analytics = useAnalytics(days);
  const data = analytics.data;
  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.analytics.intro")}</p>
      <Select value={String(days)} onValueChange={(v) => setDays(Number(v))}>
        <SelectTrigger size="sm" aria-label={t("work.analytics.days")} className="w-40">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {DAYS.map((d) => (
            <SelectItem key={d} value={String(d)}>
              {t("work.analytics.lastDays", { count: number(d) })}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <div className="grid gap-3 lg:grid-cols-2">
        {(["count", "trend", "by_state", "by_priority"] as const).map((kind) => (
          <Card key={kind}>
            <CardHeader>
              <CardTitle className="text-sm">{kindLabel(kind)}</CardTitle>
            </CardHeader>
            <CardContent>
              <WidgetBody widget={{ id: kind, kind, cycle_id: null }} analytics={data} />
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}
