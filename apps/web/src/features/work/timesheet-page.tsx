import { ChevronLeft, ChevronRight, Download } from "lucide-react";
import { useMemo, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { dateTime, number, t } from "@/i18n";
import type { TimesheetRow, WorkLog } from "@/protocol";
import { type Range, useTimesheet } from "./api-more";

/** "1h 05m" or "45m". */
export function formatMinutes(value: number | bigint): string {
  const total = Number(value);
  if (total < 60) return t("work.worklog.minutes", { minutes: number(total) });
  return t("work.worklog.hours", {
    hours: number(Math.floor(total / 60)),
    minutes: String(total % 60).padStart(2, "0"),
  });
}

const iso = (day: Date) =>
  `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}`;

/** The day or the Monday-to-Sunday week holding `anchor`, in local time. */
export function rangeOf(anchor: Date, span: "day" | "week"): Range {
  const start = new Date(anchor.getFullYear(), anchor.getMonth(), anchor.getDate());
  if (span === "week") start.setDate(start.getDate() - ((start.getDay() + 6) % 7));
  const end = new Date(start);
  if (span === "week") end.setDate(end.getDate() + 6);
  return { from: iso(start), to: iso(end), offset: -anchor.getTimezoneOffset() };
}

function statusLabel(status: WorkLog["status"]): string {
  switch (status) {
    case "draft":
      return t("work.timesheet.draft");
    case "submitted":
      return t("work.timesheet.submitted");
    case "approved":
      return t("work.timesheet.approved");
  }
}

type Row = TimesheetRow & { id: string };
const columns = dataColumns<Row>();

/** Time logged by item and day, with the approval flow and downloads. */
export function TimesheetPage() {
  const [span, setSpan] = useState<"day" | "week">("week");
  const [anchor, setAnchor] = useState(() => new Date());
  const range = rangeOf(anchor, span);
  const { sheet, act, entry, download } = useTimesheet(range);
  const data = sheet.data;
  const days = useMemo(() => data?.days ?? [], [data]);
  const rows = useMemo<Row[]>(
    () => (data?.rows ?? []).map((row) => Object.assign({ id: row.item.id }, row)),
    [data],
  );
  const columnList = useMemo(
    () => [
      columns.accessor((row) => Number(row.item.number), {
        id: "item",
        header: t("work.timesheet.item"),
        cell: (c) =>
          t("work.timesheet.itemName", {
            number: String(c.row.original.item.number),
            title: c.row.original.item.title,
          }),
      }),
      ...days.map((day, i) =>
        columns.accessor((row) => row.minutes[i] ?? 0, {
          id: `day:${day}`,
          header: day,
          cell: (c) => (Number(c.getValue()) ? formatMinutes(c.getValue()) : ""),
        }),
      ),
      columns.accessor((row) => row.total_minutes, {
        id: "total",
        header: t("work.timesheet.total"),
        cell: (c) => <span className="font-medium">{formatMinutes(c.getValue())}</span>,
      }),
    ],
    [days],
  );
  const step = (by: number) =>
    setAnchor((now) => {
      const next = new Date(now);
      next.setDate(next.getDate() + by * (span === "week" ? 7 : 1));
      return next;
    });
  const entries = rows.flatMap((row) => row.entries.map((e) => ({ ...e, row })));

  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.timesheet.intro")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          value={span}
          onValueChange={(v) => v && setSpan(v as "day" | "week")}
        >
          <ToggleGroupItem value="day">{t("work.timesheet.day")}</ToggleGroupItem>
          <ToggleGroupItem value="week">{t("work.timesheet.week")}</ToggleGroupItem>
        </ToggleGroup>
        <Button
          size="icon-sm"
          variant="outline"
          aria-label={t("work.timesheet.previous")}
          onClick={() => step(-1)}
        >
          <ChevronLeft />
        </Button>
        <Button size="sm" variant="outline" onClick={() => setAnchor(new Date())}>
          {t("work.timesheet.today")}
        </Button>
        <Button
          size="icon-sm"
          variant="outline"
          aria-label={t("work.timesheet.next")}
          onClick={() => step(1)}
        >
          <ChevronRight />
        </Button>
        <span className="text-sm font-medium">
          {span === "week"
            ? t("work.timesheet.range", { from: range.from, to: range.to })
            : range.from}
        </span>
        <div className="ml-auto flex gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={!data || data.draft === 0}
            onClick={() => act.mutate("submit")}
          >
            {t("work.timesheet.submit")}
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={!data || data.submitted === 0}
            onClick={() => act.mutate("approve")}
          >
            {t("work.timesheet.approveAll")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="gap-1.5"
            onClick={() => void download("csv")}
          >
            <Download aria-hidden />
            {t("work.timesheet.csv")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="gap-1.5"
            onClick={() => void download("xlsx")}
          >
            <Download aria-hidden />
            {t("work.timesheet.xlsx")}
          </Button>
        </div>
      </div>
      <DataTable
        data={rows}
        columns={columnList}
        getRowId={(row) => row.id}
        label={t("work.sidebar.timesheet")}
        loading={sheet.isPending}
        empty={t("work.timesheet.empty")}
        pageSizes={[50]}
      />
      {data && rows.length > 0 && (
        <dl
          aria-label={t("work.timesheet.total")}
          className="flex flex-wrap gap-x-6 gap-y-1 text-sm"
        >
          {days.map((day, i) => (
            <div key={day} className="flex gap-1.5">
              <dt className="text-ink-muted">{day}</dt>
              <dd className="tabular-nums">{formatMinutes(data.day_totals[i] ?? 0)}</dd>
            </div>
          ))}
          <div className="flex gap-1.5 font-medium">
            <dt>{t("work.timesheet.total")}</dt>
            <dd className="tabular-nums">{formatMinutes(data.total_minutes)}</dd>
          </div>
          <div className="text-ink-muted">
            {t("work.timesheet.counts", {
              draft: number(data.draft),
              submitted: number(data.submitted),
              approved: number(data.approved),
            })}
          </div>
        </dl>
      )}
      {entries.length > 0 && (
        <section aria-label={t("work.timesheet.entries")} className="flex flex-col gap-2">
          <h2 className="text-sm font-medium">{t("work.timesheet.entries")}</h2>
          <ul className="flex flex-col gap-1">
            {entries.map((e) => (
              <li key={e.id} className="flex items-center gap-3 text-sm">
                <span className="w-40 text-ink-muted">{dateTime(Number(e.started_at))}</span>
                <span className="w-16 tabular-nums">{formatMinutes(e.minutes)}</span>
                <span className="flex-1 truncate">{e.note}</span>
                <span className="text-xs text-ink-muted">{statusLabel(e.status)}</span>
                {e.status === "submitted" && (
                  <Button
                    size="xs"
                    variant="outline"
                    onClick={() => entry.mutate({ id: e.id, action: "approve" })}
                  >
                    {t("work.timesheet.approve")}
                  </Button>
                )}
                {e.status !== "draft" && (
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => entry.mutate({ id: e.id, action: "send-back" })}
                  >
                    {t("work.timesheet.sendBack")}
                  </Button>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
