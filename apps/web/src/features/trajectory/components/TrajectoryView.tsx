import { ClockIcon, SearchIcon, SquareMinusIcon, SquarePlusIcon } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { SessionEnvelope } from "@/api/types";
import { formatMs } from "@/features/stats/model/build-stats";
import { t } from "@/i18n";
import { useQueryParam } from "@/lib/router";
import { cn } from "@/lib/utils";
import {
  buildTrajectory,
  type LedgerRow,
  ledgerRows,
  matchesSearch,
  previewText,
  replyDuration,
  requestIdOf,
  type TrajectoryRecord,
} from "../model/build-trajectory";
import { buildTimeline, focusIds, type TimeRange } from "../model/timeline";
import KindBadge from "./KindBadge";
import RecordInspector, { type Selection } from "./RecordInspector";
import TrajectoryTimeline from "./TrajectoryTimeline";

const DURATION_KEY = "ingenious.trajectory.duration";

/** Whether the timeline uses recorded durations; a per-browser preference. */
function storedDuration(): boolean {
  try {
    return window.localStorage.getItem(DURATION_KEY) === "true";
  } catch {
    return false;
  }
}

/** Pixels from the bottom that still count as following new rows. */
const FOLLOW_SLACK = 40;

const MONO = "font-mono text-[11.5px]";

/** A record's duration and output tokens, for the ledger's right edge. */
function rowMeta(record: TrajectoryRecord): string {
  if (record.kind === "tool") {
    return record.startedAt !== null && record.endedAt !== null
      ? formatMs(record.endedAt - record.startedAt)
      : "";
  }
  if (record.kind === "assistant") {
    const duration = replyDuration(record);
    const parts = [
      ...(duration === null ? [] : [formatMs(duration)]),
      ...(record.usage ? [t("trajectory.tokens", { count: record.usage.output })] : []),
    ];
    return parts.join(" · ");
  }
  return "";
}

function rowLabel(record: TrajectoryRecord): string {
  const kind = record.kind.toUpperCase();
  return record.kind === "assistant"
    ? t("trajectory.trajectoryView.requestRow", {
        request: record.request,
        kind,
        preview: record.preview,
      })
    : `${kind}, ${record.preview}`;
}

function Preview({ record }: { record: TrajectoryRecord }) {
  if (record.kind === "tool") {
    const args = JSON.stringify(record.args);
    return (
      <span
        className="grid min-w-0 grid-cols-[clamp(180px,calc(36cqw-56px),480px)_minmax(0,1fr)] items-baseline gap-2"
        title={record.preview}
      >
        <span className="flex min-w-0 items-baseline">
          <span className={cn(MONO, "font-medium")}>{record.name}</span>
          <span className={cn(MONO, "truncate pl-1.5 text-muted-foreground")}>{args}</span>
        </span>
        {record.output !== null && (
          <span className="flex min-w-0 items-baseline gap-1.5">
            <span className="text-muted-foreground">→</span>
            <span
              className={cn(
                MONO,
                "truncate",
                record.status === "failed" ? "text-destructive" : "text-muted-foreground",
              )}
            >
              {previewText(record.output)}
            </span>
          </span>
        )}
      </span>
    );
  }
  return (
    <span
      className={cn("block truncate", record.kind === "context" && "text-muted-foreground")}
      title={record.preview}
    >
      {record.preview}
    </span>
  );
}

const ROW = "h-[30px] cursor-pointer text-xs";

/** Rows rendered at once; earlier ones are revealed on request, so a long
 * session's ledger stays small in the page. */
const WINDOW = 200;

/** The ledger row a selection points at: a request selects its reply's. */
const rowId = (selected: string | null) => selected?.replace(/^request:/, "reply:") ?? null;

function RecordRow({
  row,
  selected,
  activeTurn,
  focus,
  onSelect,
  onFlip,
}: {
  row: Extract<LedgerRow, { type: "record" }>;
  selected: string | null;
  activeTurn: number | null;
  /** The records a timeline range covers; `null` without a range. */
  focus: Set<string> | null;
  onSelect: (id: string) => void;
  onFlip: (key: string) => void;
}) {
  const { record } = row;
  const isSelected = selected === record.id;
  const requestSelected = record.kind === "assistant" && selected === requestIdOf(record);
  const inActiveTurn =
    activeTurn !== null && record.turn === activeTurn && record.preview !== "Initial System Prompt";
  const outside = focus !== null && !focus.has(record.id);
  return (
    <tr
      data-id={record.id}
      data-active-turn={inActiveTurn || undefined}
      data-timeline-focus={focus === null ? undefined : outside ? "outside" : "inside"}
      aria-label={rowLabel(record)}
      aria-selected={isSelected}
      tabIndex={0}
      onClick={() => onSelect(record.id)}
      onDoubleClick={() => {
        if (record.kind === "assistant" && record.toolCalls > 0) onFlip(`calls:${record.id}`);
        else if (row.turnStart) onFlip(`turn:${record.turn}`);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect(record.id);
        }
      }}
      className={cn(
        ROW,
        "border-b border-border/40 hover:bg-muted/50",
        row.turnStart && "border-t border-t-border",
        isSelected && "bg-muted",
        outside && "opacity-[0.24]",
      )}
    >
      <td className="relative w-[112px] pr-2 pl-1 @max-[620px]:w-[50px] @max-[620px]:pr-[3px]">
        {inActiveTurn && (
          <span aria-hidden className="absolute -top-px -bottom-px left-0 w-0.5 bg-blue-500/30" />
        )}
        {isSelected && <span aria-hidden className="absolute inset-y-0 left-0 w-0.5 bg-blue-600" />}
        {row.turnStart && record.turn !== null && (
          <span
            className={cn(
              "absolute top-0 left-0 z-[3] rounded-br-[2px] bg-muted px-[5px] py-px font-mono text-[8px] leading-[10px] text-muted-foreground",
              inActiveTurn && "bg-blue-500/20 text-blue-700 dark:text-blue-300",
            )}
          >
            <span className="@max-[620px]:hidden">
              {t("trajectory.trajectoryView.turn", { turn: record.turn })}
            </span>
            <span className="hidden @max-[620px]:inline">#{record.turn}</span>
          </span>
        )}
        {record.kind === "assistant" && (
          <button
            type="button"
            aria-label={t("trajectory.trajectoryView.request", { request: record.request })}
            aria-pressed={requestSelected}
            title={t("trajectory.trajectoryView.request", { request: record.request })}
            onClick={(e) => {
              e.stopPropagation();
              onSelect(requestIdOf(record));
            }}
            onDoubleClick={(e) => e.stopPropagation()}
            className="group absolute -top-2 left-3 z-[6] size-4 @max-[620px]:left-1.5"
          >
            <span
              className={cn(
                "absolute top-[5.5px] left-[5.5px] size-[5px] rounded-full bg-muted-foreground/50 ring-2 ring-background group-hover:bg-blue-600",
                requestSelected && "bg-blue-600",
              )}
            />
          </button>
        )}
        <span className="flex justify-end">
          <KindBadge kind={record.kind} />
        </span>
      </td>
      <td className="max-w-0 pr-2">
        <Preview record={record} />
      </td>
      <td className="w-[112px] pr-3 text-right @max-[620px]:w-[84px] @max-[620px]:pr-2 text-[11px] whitespace-nowrap text-muted-foreground tabular-nums">
        {rowMeta(record)}
      </td>
    </tr>
  );
}

function SummaryRow({
  row,
  onOpen,
}: {
  row: Extract<LedgerRow, { type: "calls" | "turn" }>;
  onOpen: () => void;
}) {
  const kind = row.type === "turn" ? "turn" : "assistant";
  return (
    <tr
      aria-label={t("trajectory.trajectoryView.collapsedSummary", { kind, summary: row.summary })}
      tabIndex={0}
      title={t("trajectory.trajectoryView.openThisGroup")}
      onClick={onOpen}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpen();
        }
      }}
      className={cn(ROW, "border-b border-border/40 text-muted-foreground hover:bg-muted/50")}
    >
      <td />
      <td colSpan={2} className={row.type === "calls" ? "pl-4" : ""}>
        … {row.summary}
      </td>
    </tr>
  );
}

function FoldButton({
  label,
  folded,
  onToggle,
}: {
  label: string;
  folded: boolean;
  onToggle: () => void;
}) {
  const Icon = folded ? SquarePlusIcon : SquareMinusIcon;
  return (
    <button
      type="button"
      aria-label={t(
        folded ? "trajectory.trajectoryView.expand" : "trajectory.trajectoryView.collapse",
        {
          what: label.toLocaleLowerCase(),
        },
      )}
      title={t(folded ? "trajectory.trajectoryView.expand" : "trajectory.trajectoryView.collapse", {
        what: label.toLocaleLowerCase(),
      })}
      aria-pressed={folded}
      onClick={onToggle}
      className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-xs text-muted-foreground hover:bg-muted hover:text-foreground aria-pressed:text-foreground"
    >
      <Icon aria-hidden className="size-3" />
      {label}
    </button>
  );
}

/**
 * The Trajectory tab: every record of the session in a ledger, with fold
 * and search controls, and an inspector beside it for the selected record
 * (`?record=` in the URL, which Inspect in the chat sets).
 */
export default function TrajectoryView({
  events,
  loaded = true,
  hasOlder,
  loadingOlder,
  onLoadOlder,
}: {
  events: SessionEnvelope[];
  /** Whether the session's history has arrived; until then the ledger
   * says it is loading rather than empty. */
  loaded?: boolean;
  hasOlder: boolean;
  loadingOlder: boolean;
  onLoadOlder: () => void;
}) {
  const { records } = useMemo(() => buildTrajectory(events), [events]);
  const [selected, setSelected] = useQueryParam("record");
  const [turns, setTurns] = useState(false);
  const [calls, setCalls] = useState(false);
  const [query, setQuery] = useState("");
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  const [limit, setLimit] = useState(WINDOW);
  const [width, setWidth] = useState<number | null>(null);
  const [actualDuration, setActualDuration] = useState(storedDuration);
  const [range, setRange] = useState<TimeRange | null>(null);
  const mode = actualDuration ? "duration" : "sequence";
  const focus = useMemo(() => {
    const model = range ? buildTimeline(records, mode) : null;
    return model && range ? focusIds(model, range) : null;
  }, [records, mode, range]);
  const searchIds = useMemo(
    () =>
      query.trim() === ""
        ? null
        : new Set(records.filter((r) => matchesSearch(r, query)).map((r) => r.id)),
    [records, query],
  );
  const [tab, setTab] = useState("Summary");
  const rows = useMemo(
    () => ledgerRows(records, { turns, calls, query, flipped }),
    [records, turns, calls, query, flipped],
  );

  const selection = useMemo((): Selection | null => {
    if (!selected) return null;
    if (selected.startsWith("request:")) {
      const reply = records.find((r) => r.id === rowId(selected));
      return reply?.kind === "assistant" ? { type: "request", reply } : null;
    }
    const record = records.find((r) => r.id === selected);
    return record ? { type: "record", record } : null;
  }, [records, selected]);

  // The latest rows, reaching back far enough to hold the selected one.
  const target = rowId(selected);
  const selectedIndex = rows.findIndex((r) => r.type === "record" && r.record.id === target);
  const tail = Math.max(0, rows.length - limit);
  const firstFocused = focus
    ? rows.findIndex((r) => r.type === "record" && focus.has(r.record.id))
    : -1;
  const from = Math.min(
    tail,
    selectedIndex === -1 ? tail : selectedIndex,
    firstFocused === -1 ? tail : firstFocused,
  );
  const shown = rows.slice(from);
  const shownFirst = shown[0]?.key;

  // Follow new rows while the user is at the bottom; open at the tail.
  const scroller = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const anchor = useRef<{ top: number; height: number; firstKey?: string } | null>(null);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    // Rows added above stay out of the way of the ones being read.
    const held = anchor.current;
    if (held && shownFirst !== held.firstKey) {
      anchor.current = null;
      el.scrollTop = held.top + el.scrollHeight - held.height;
      return;
    }
    if (following.current && !selected && rows.length > 0) el.scrollTop = el.scrollHeight;
  }, [rows, selected, shownFirst]);

  // Bring a record chosen from elsewhere, such as Inspect, into view.
  useEffect(() => {
    if (!selected) return;
    const row = scroller.current?.querySelector(`[data-id="${CSS.escape(rowId(selected) ?? "")}"]`);
    if (row && "scrollIntoView" in row) row.scrollIntoView({ block: "nearest" });
  }, [selected]);

  // A range brings its rows into view once, however often new events
  // rebuild the same set.
  const nearest = useRef<string | null>(null);
  const focusKey = useRef("");
  useEffect(() => {
    const key = focus ? [...focus].join("\n") : "";
    if (key === focusKey.current) return;
    focusKey.current = key;
    const pane = scroller.current;
    if (!focus || !pane) return;
    const inside = [...pane.querySelectorAll<HTMLElement>('tr[data-timeline-focus="inside"]')];
    if (inside.length === 0) return;
    const clicked = nearest.current
      ? pane.querySelector<HTMLElement>(`[data-id="${CSS.escape(nearest.current)}"]`)
      : null;
    nearest.current = null;
    const height =
      inside[inside.length - 1].getBoundingClientRect().bottom -
      inside[0].getBoundingClientRect().top;
    const tall = !clicked && height > pane.clientHeight;
    const target = clicked ?? (tall ? inside[0] : inside[Math.floor((inside.length - 1) / 2)]);
    if ("scrollIntoView" in target) {
      following.current = false;
      target.scrollIntoView({ behavior: "smooth", block: tall ? "start" : "center" });
    }
  }, [focus]);

  // Selecting a row the range dims means the range is done with.
  const select = (id: string) => {
    const target = rowId(id);
    if (focus && target && !focus.has(target)) setRange(null);
    setSelected(id);
  };

  /** Remembers the scroll position before adding rows at the top. */
  const holdScroll = (firstKey: string | undefined) => {
    const el = scroller.current;
    if (!el) return;
    following.current = false;
    anchor.current = { top: el.scrollTop, height: el.scrollHeight, firstKey };
  };

  const flip = (key: string) =>
    setFlipped((all) => {
      const next = new Set(all);
      if (!next.delete(key)) next.add(key);
      return next;
    });

  const activeTurn =
    selection?.type === "request" ? selection.reply.turn : (selection?.record.turn ?? null);

  return (
    <section
      aria-label={t("trajectory.trajectoryView.trajectory")}
      className="flex min-h-0 w-full min-w-0 flex-1 flex-col"
    >
      <div
        role="toolbar"
        aria-label={t("trajectory.trajectoryView.trajectoryToolbar")}
        className="flex items-center gap-1 border-b px-1 py-1"
      >
        <button
          type="button"
          aria-label={t("trajectory.trajectoryView.useActualDuration")}
          aria-pressed={actualDuration}
          title={
            actualDuration
              ? t("trajectory.trajectoryView.useEqualWidthOperations")
              : t("trajectory.trajectoryView.useActualDuration")
          }
          onClick={() => {
            const next = !actualDuration;
            setActualDuration(next);
            setRange(null);
            try {
              window.localStorage.setItem(DURATION_KEY, String(next));
            } catch {
              // Without storage the choice lasts until the page closes.
            }
          }}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-xs text-muted-foreground hover:bg-muted hover:text-foreground aria-pressed:bg-muted aria-pressed:text-foreground"
        >
          <ClockIcon aria-hidden className="size-3" />
          {t("trajectory.trajectoryView.duration")}
        </button>
        <FoldButton
          label={t("trajectory.trajectoryView.turns")}
          folded={turns}
          onToggle={() => {
            setTurns((v) => !v);
            setFlipped(new Set());
          }}
        />
        <FoldButton
          label={t("trajectory.trajectoryView.calls")}
          folded={calls}
          onToggle={() => {
            setCalls((v) => !v);
            setFlipped(new Set());
          }}
        />
        <label className="ml-auto flex h-6 w-48 items-center gap-1 rounded-md border bg-background px-1.5 text-xs">
          <SearchIcon aria-hidden className="size-3 text-muted-foreground" />
          <input
            type="search"
            aria-label={t("trajectory.trajectoryView.searchTrajectory")}
            placeholder={t("common.search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="min-w-0 flex-1 bg-transparent outline-none"
          />
        </label>
      </div>
      <TrajectoryTimeline
        records={records}
        mode={mode}
        range={range}
        selectedId={rowId(selected)}
        searchIds={searchIds}
        hasOlder={hasOlder}
        loadingOlder={loadingOlder}
        onLoadOlder={() => {
          holdScroll(shown[0]?.key);
          onLoadOlder();
        }}
        onRangeChange={setRange}
        onSelect={setSelected}
        onFocusRecord={(id) => {
          nearest.current = id;
        }}
      />
      <div className="flex min-h-0 flex-1">
        <div
          ref={scroller}
          onScroll={(e) => {
            const el = e.currentTarget;
            following.current = el.scrollHeight - el.scrollTop - el.clientHeight < FOLLOW_SLACK;
          }}
          className="min-h-0 min-w-0 flex-1 overflow-auto [container-type:inline-size]"
        >
          {(from > 0 || hasOlder) && (
            <p className="py-2 text-center">
              <button
                type="button"
                disabled={loadingOlder}
                onClick={() => {
                  holdScroll(shown[0]?.key);
                  if (from > 0) setLimit((n) => n + WINDOW);
                  else onLoadOlder();
                }}
                className="text-xs text-muted-foreground hover:text-foreground"
              >
                {loadingOlder
                  ? t("trajectory.trajectoryView.loadingEarlierHistory")
                  : t("trajectory.trajectoryView.loadEarlierHistory")}
              </button>
            </p>
          )}
          {records.length === 0 ? (
            <p role="status" className="py-8 text-center text-sm text-muted-foreground">
              {loaded
                ? t("trajectory.trajectoryView.noRecordsYetTheTrajectory")
                : t("trajectory.trajectoryView.loadingTrajectory")}
            </p>
          ) : (
            <table
              aria-label={t("trajectory.trajectoryView.trajectoryLedger")}
              className="w-full table-fixed border-collapse"
            >
              <tbody>
                {shown.map((row) =>
                  row.type === "record" ? (
                    <RecordRow
                      key={row.key}
                      row={row}
                      selected={selected}
                      activeTurn={activeTurn}
                      focus={focus}
                      onSelect={select}
                      onFlip={flip}
                    />
                  ) : (
                    <SummaryRow key={row.key} row={row} onOpen={() => flip(row.key)} />
                  ),
                )}
              </tbody>
            </table>
          )}
        </div>
        {selection && (
          <RecordInspector
            selection={selection}
            records={records}
            tab={tab}
            onTab={setTab}
            width={width}
            onWidth={setWidth}
            onSelect={select}
            onClose={() => setSelected(null)}
          />
        )}
      </div>
    </section>
  );
}
