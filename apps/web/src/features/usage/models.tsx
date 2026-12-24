import { useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Badge } from "@/components/ui/badge";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { number, t } from "@/i18n";
import type { ModelStat } from "@/protocol";
import { formatMs, formatTokens } from "../insights/model";
import { useModelStats } from "./api";

const columns = dataColumns<ModelStat>();
const columnList = [
  columns.accessor((m) => `${m.provider}/${m.model}`, {
    id: "model",
    header: t("usage.models.model"),
    cell: (c) => (
      <span className="flex items-center gap-2">
        <span className="font-medium">{c.row.original.model}</span>
        <span className="text-xs text-ink-muted">{c.row.original.provider}</span>
        {c.row.original.local && <Badge variant="secondary">{t("usage.models.local")}</Badge>}
      </span>
    ),
  }),
  columns.accessor("calls", { header: t("usage.models.calls"), cell: (c) => number(c.getValue()) }),
  columns.accessor("input", {
    header: t("usage.models.tokensIn"),
    cell: (c) => formatTokens(c.getValue(), number),
  }),
  columns.accessor("output", {
    header: t("usage.models.tokensOut"),
    cell: (c) => formatTokens(c.getValue(), number),
  }),
  columns.accessor((m) => m.avg_latency_ms ?? -1, {
    id: "latency",
    header: t("usage.models.latency"),
    cell: (c) =>
      c.row.original.avg_latency_ms === null
        ? "—"
        : formatMs(c.row.original.avg_latency_ms, number),
  }),
  columns.accessor((m) => m.avg_first_token_ms ?? -1, {
    id: "firstToken",
    header: t("usage.models.firstToken"),
    cell: (c) =>
      c.row.original.avg_first_token_ms === null
        ? "—"
        : formatMs(c.row.original.avg_first_token_ms, number),
  }),
];

/** Calls, tokens and speed per model over the last week or month. */
export function ModelStatsTable() {
  const [days, setDays] = useState("7");
  const stats = useModelStats(Number(days));
  return (
    <section aria-labelledby="model-stats" className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <h2 id="model-stats" className="flex-1 font-medium">
          {t("usage.models.title")}
        </h2>
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          value={days}
          onValueChange={(v) => v && setDays(v)}
          aria-label={t("usage.trend.range")}
        >
          <ToggleGroupItem value="7">{t("usage.models.week")}</ToggleGroupItem>
          <ToggleGroupItem value="30">{t("usage.models.month")}</ToggleGroupItem>
        </ToggleGroup>
      </div>
      <DataTable
        data={stats.data?.models ?? []}
        columns={columnList}
        getRowId={(m) => `${m.provider}/${m.model}`}
        label={t("usage.models.title")}
        loading={stats.isPending}
        empty={t("usage.models.none")}
        searchPlaceholder={t("web.usage.searchModels")}
        pageSizes={[25, 50]}
      />
    </section>
  );
}
