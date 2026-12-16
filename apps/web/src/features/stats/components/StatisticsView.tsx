import { useMemo, useState } from "react";
import type { SessionEnvelope, SessionStats } from "@/api/types";
import { useCopy } from "@/components/markdown/code-tools";
import Markdown from "@/components/markdown/Markdown";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { type MessageKey, t } from "@/i18n";
import { cn } from "@/lib/utils";
import { useSessionStats } from "../hooks/use-session-stats";
import {
  answerPreview,
  buildStats,
  type CodeLine,
  cacheHit,
  callGroups,
  contextTokens,
  diffLines,
  type EventStat,
  formatChars,
  formatClock,
  formatClockMs,
  formatKTokens,
  formatMs,
  type StepStat,
  stepTiming,
  TEXT_LIMIT,
  type Timing,
  type ToolStat,
  type TurnStat,
  type TurnState,
  turnTotals,
} from "../model/build-stats";

type Basis = "latest" | "cumulative";

const COLUMNS: { label: MessageKey; hint: MessageKey; width: string }[] = [
  { label: "stats.column.turnStep", hint: "stats.column.turnStepHint", width: "13%" },
  { label: "stats.column.trigger", hint: "stats.column.triggerHint", width: "15%" },
  { label: "stats.column.execution", hint: "stats.column.executionHint", width: "13.5%" },
  { label: "stats.column.context", hint: "stats.column.contextHint", width: "5.5%" },
  { label: "stats.column.output", hint: "stats.column.outputHint", width: "5.5%" },
  { label: "stats.column.cacheHit", hint: "stats.column.cacheHitHint", width: "6.5%" },
  { label: "stats.column.firstToken", hint: "stats.column.firstTokenHint", width: "6%" },
  { label: "stats.column.modelTime", hint: "stats.column.modelTimeHint", width: "6%" },
  { label: "stats.column.outputSpeed", hint: "stats.column.outputSpeedHint", width: "7.5%" },
  { label: "stats.column.toolTime", hint: "stats.column.toolTimeHint", width: "6%" },
  { label: "stats.column.totalTime", hint: "stats.column.totalTimeHint", width: "15.5%" },
];

/** A figure whose inputs were not recorded: a dash that says so. */
function Dash() {
  return <span title={t("stats.statisticsView.notRecorded")}>—</span>;
}

const ms = (value: number | null) => (value === null ? <Dash /> : formatMs(value));
const tps = (value: number | null) =>
  value === null ? <Dash /> : t("chat.sessionMetrics.speed", { tps: value.toFixed(1) });

const TOOL_COLORS = [
  "bg-blue-500",
  "bg-green-500",
  "bg-violet-500",
  "bg-amber-500",
  "bg-pink-500",
  "bg-teal-500",
];

const TOOL_TEXT = [
  "text-blue-600 dark:text-blue-400",
  "text-green-600 dark:text-green-400",
  "text-violet-600 dark:text-violet-400",
  "text-amber-600 dark:text-amber-400",
  "text-pink-600 dark:text-pink-400",
  "text-teal-600 dark:text-teal-400",
];

const toolTone = (name: string) => {
  let hash = 0;
  for (const c of name) hash = (hash * 31 + c.charCodeAt(0)) >>> 0;
  return hash % TOOL_COLORS.length;
};

/** A stable colour per tool name, as a fill and as text. */
const toolColor = (name: string) => TOOL_COLORS[toolTone(name)];
const toolText = (name: string) => TOOL_TEXT[toolTone(name)];

/** Gaps between steps below this are scheduler noise and stay hidden. */
const STEP_GAP_MIN_MS = 1_000;

/**
 * The time bar: its length on a square-root scale against the longest at
 * its level, split into first token, generation, tools and the rest.
 */
function TimeBar({
  timing,
  longest,
  startedAt = null,
  gapMs = null,
}: {
  timing: Timing;
  longest: number;
  startedAt?: number | null;
  gapMs?: number | null;
}) {
  const total = timing.totalMs;
  if (total === null) return <Dash />;
  const parts = [
    { ms: timing.firstTokenMs ?? 0, color: "bg-sky-300" },
    { ms: timing.generationMs ?? 0, color: "bg-blue-600" },
    { ms: timing.toolMs ?? 0, color: "bg-orange-400" },
    { ms: timing.otherMs ?? 0, color: "bg-muted-foreground/30" },
  ];
  const width = longest > 0 ? (Math.sqrt(total) / Math.sqrt(longest)) * 100 : 0;
  const title = [
    ...(startedAt === null ? [] : [t("stats.timeBar.started", { time: formatClock(startedAt) })]),
    t("stats.timeBar.firstToken", { time: formatMs(timing.firstTokenMs) }),
    t("stats.timeBar.generation", { time: formatMs(timing.generationMs) }),
    t("stats.timeBar.toolCalls", { time: formatMs(timing.toolMs ?? 0) }),
    t("stats.timeBar.other", { time: formatMs(timing.otherMs) }),
    t("stats.timeBar.total", { time: formatMs(total) }),
    ...(gapMs !== null && gapMs >= STEP_GAP_MIN_MS
      ? [t("stats.timeBar.gap", { time: formatMs(gapMs) })]
      : []),
  ].join(" · ");
  return (
    <span className="flex items-center gap-2" title={title}>
      <span className="flex h-2 w-16 shrink-0">
        <span className="flex h-2 overflow-hidden rounded-sm" style={{ width: `${width}%` }}>
          {parts.map((part) => (
            <span
              key={part.color}
              className={part.color}
              style={{ width: `${total > 0 ? (part.ms / total) * 100 : 0}%` }}
            />
          ))}
        </span>
      </span>
      <span className="tabular-nums">{formatMs(total)}</span>
    </span>
  );
}

function CacheCell({ usage }: { usage: StepStat["usage"] }) {
  const hit = usage ? cacheHit(usage) : null;
  if (!usage || hit === null) return <Dash />;
  return (
    <span
      title={t("stats.statisticsView.cacheReadInputCacheWrite", {
        value: usage.cache_read.toLocaleString(),
        value2: usage.input.toLocaleString(),
        value3: usage.cache_write.toLocaleString(),
      })}
    >
      {hit}
    </span>
  );
}

const WARN = "ml-1.5 font-normal text-amber-600 dark:text-amber-400";

/** A row's state beside its label: running, interrupted or failed, and a
 * cache miss when less than half the prompt came from cache. */
function Markers({ state, usage }: { state?: TurnState; usage: StepStat["usage"] }) {
  const prompt = usage ? contextTokens(usage) : 0;
  const miss = usage !== null && prompt > 0 && usage.cache_read / prompt < 0.5;
  return (
    <>
      {state === "running" && (
        <span className="ml-1.5 font-normal text-blue-600">
          {t("stats.statisticsView.running")}
        </span>
      )}
      {state === "interrupted" && (
        <span className={WARN}>{t("stats.statisticsView.interrupted")}</span>
      )}
      {state === "failed" && (
        <span
          className="ml-1.5 font-normal text-muted-foreground"
          title={t("stats.statisticsView.theTurnClosedWithoutA")}
        >
          {t("stats.statisticsView.failed")}
        </span>
      )}
      {miss && (
        <span className={WARN} title={t("stats.statisticsView.thePromptBarelyHitThe")}>
          {t("stats.statisticsView.cacheMiss")}
        </span>
      )}
    </>
  );
}

const PILL =
  "inline-flex h-[19px] items-center gap-1 rounded-[2px] border-[0.5px] bg-muted px-1.5 text-[10px]";

function FailedPill({ count }: { count: number }) {
  return (
    <span
      className="mr-1.5 inline-flex h-[19px] items-center rounded-[2px] bg-destructive px-1.5 text-[10px] font-semibold text-background"
      title={t("stats.statisticsView.failedCallsHint", { count })}
    >
      {t("stats.statisticsView.failed2", { count })}
    </span>
  );
}

/** What a group of calls produced: lines read, lines changed or characters. */
function ToolOutputStat({ name, calls }: { name: string; calls: ToolStat[] }) {
  if (name === "read") {
    const lines = calls.reduce((a, c) => a + c.lines, 0);
    return lines > 0 ? (
      <span> {t("stats.statisticsView.lines", { value: lines.toLocaleString() })}</span>
    ) : null;
  }
  if (name === "edit" || name === "write") {
    const added = calls.reduce((a, c) => a + (c.added ?? 0), 0);
    const removed = calls.reduce((a, c) => a + (c.removed ?? 0), 0);
    if (added === 0 && removed === 0) return null;
    return (
      <span>
        {" "}
        {added > 0 && (
          <span className="text-green-700 dark:text-green-400">
            {removed > 0
              ? t("stats.statisticsView.added", { count: added.toLocaleString() })
              : t("stats.statisticsView.addedLines", { count: added.toLocaleString() })}
          </span>
        )}
        {added > 0 && removed > 0 && " "}
        {removed > 0 && (
          <span className="text-red-700 dark:text-red-400">
            {added > 0
              ? t("stats.statisticsView.removed", { count: removed.toLocaleString() })
              : t("stats.statisticsView.removedLines", { count: removed.toLocaleString() })}
          </span>
        )}
      </span>
    );
  }
  const chars = calls.reduce((a, c) => a + c.chars, 0);
  return chars > 0 ? <span> {formatChars(chars)}</span> : null;
}

const CLIP = "inline-block max-w-[380px] truncate align-bottom";

/** A step's Execution cell: up to three call groups by tool and target,
 * or the answer's first line when it called none. */
function StepExecution({ step }: { step: StepStat }) {
  const failed = step.tools.filter((t) => t.isError).length;
  if (step.tools.length === 0) {
    const preview = answerPreview(step.answer);
    return (
      <span className={CLIP} title={step.answer ?? undefined}>
        {step.endedAt === null
          ? t("stats.statisticsView.generating")
          : step.answer
            ? t("stats.statisticsView.answerShort")
            : t("stats.statisticsView.noAnswer")}
        {preview && <span className="text-muted-foreground"> · {preview}</span>}
      </span>
    );
  }
  const groups = callGroups(step.tools);
  const shown = groups.slice(0, 3);
  const hidden = step.tools.length - shown.reduce((a, g) => a + g.calls.length, 0);
  return (
    <span className={CLIP}>
      {failed > 0 && <FailedPill count={failed} />}
      {shown.map((group, i) => (
        <span key={group.key}>
          {i > 0 && <span className="mx-1 text-muted-foreground/60">·</span>}
          <span className={cn("font-medium", toolText(group.name))}>{group.name}</span>
          {group.calls.length > 1 && (
            <span className={cn(PILL, "mx-[3px] px-[5px]")}>×{group.calls.length}</span>
          )}
          {group.hint && <span className="text-muted-foreground"> {group.hint}</span>}
          <ToolOutputStat name={group.name} calls={group.calls} />
        </span>
      ))}
      {hidden > 0 && (
        <span className="text-muted-foreground">
          {" "}
          {t("stats.statisticsView.moreCalls", { hidden })}
        </span>
      )}
    </span>
  );
}

/** A turn's tool tally: up to three pills by call count, the output they
 * produced, and a bar of the tool mix. */
function Tally({ turn }: { turn: TurnStat }) {
  const tools = turn.steps.flatMap((s) => s.tools);
  if (tools.length === 0) {
    const answer = [...turn.steps].reverse().find((s) => s.answer)?.answer ?? null;
    const preview = answerPreview(answer);
    return (
      <span className={CLIP} title={answer ?? undefined}>
        {turn.state === "running"
          ? t("stats.statisticsView.generating")
          : answer
            ? t("stats.statisticsView.answerShort")
            : t("stats.statisticsView.noAnswer")}
        {preview && <span className="text-muted-foreground"> · {preview}</span>}
      </span>
    );
  }
  const counts = new Map<string, number>();
  for (const tool of tools) counts.set(tool.name, (counts.get(tool.name) ?? 0) + 1);
  const sorted = [...counts].sort((a, b) => b[1] - a[1]);
  const chars = tools.reduce((a, t) => a + t.chars, 0);
  const failed = tools.filter((t) => t.isError).length;
  return (
    <span
      className="block max-w-[380px]"
      title={t("stats.statisticsView.calls", {
        count: tools.length,
        value: sorted.map(([n, c]) => `${n} ×${c}`).join(" · "),
      })}
    >
      <span className="flex flex-wrap items-center gap-1.5">
        {failed > 0 && <FailedPill count={failed} />}
        {sorted.slice(0, 3).map(([name, count]) => (
          <span key={name} className={PILL}>
            <span aria-hidden className={cn("size-1.5 rounded-full", toolColor(name))} />
            {name} ×{count}
          </span>
        ))}
        {sorted.length > 3 && (
          <span className={cn(PILL, "text-muted-foreground")}>
            {t("stats.statisticsView.more", { value: sorted.length - 3 })}
          </span>
        )}
        {chars > 0 && (
          <span
            className={cn(PILL, "text-muted-foreground")}
            title={t("stats.statisticsView.charactersOfToolOutputIn", {
              value: chars.toLocaleString(),
            })}
          >
            → {formatChars(chars)}
          </span>
        )}
      </span>
      <span aria-hidden className="mt-[5px] flex h-1 overflow-hidden rounded-sm bg-muted">
        {sorted.map(([name, count]) => (
          <span key={name} className={toolColor(name)} style={{ flexGrow: count }} />
        ))}
      </span>
    </span>
  );
}

/** Calls listed in a step's details. */
const CALL_LIMIT = 12;
/** Lines shown in one code block. */
const CODE_LINE_LIMIT = 400;

function CodeBlock({ lines, wrap }: { lines: CodeLine[]; wrap: boolean }) {
  const shown = lines.slice(0, CODE_LINE_LIMIT);
  return (
    <pre
      className={cn(
        "m-0 max-h-80 overflow-auto px-2 py-1.5 font-mono text-[11px] leading-4",
        wrap ? "whitespace-pre-wrap break-words" : "whitespace-pre",
      )}
    >
      {shown.map((line, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: lines have no identity
          key={i}
          className={cn(
            "block",
            line.sign === "+" && "bg-green-500/10 text-green-800 dark:text-green-300",
            line.sign === "−" && "bg-red-500/10 text-red-800 dark:text-red-300",
          )}
        >
          {line.sign === " " ? line.text : `${line.sign} ${line.text}`}
        </span>
      ))}
      {shown.length < lines.length && (
        <span className="block py-1.5 text-muted-foreground">
          {t("stats.statisticsView.showingTheFirstOfLines", {
            value: shown.length.toLocaleString(),
            value2: lines.length.toLocaleString(),
          })}
        </span>
      )}
    </pre>
  );
}

const plain = (text: string): CodeLine[] =>
  (text === "" ? [] : text.split("\n")).map((line) => ({ sign: " ", text: line }));

/** A read's file: its path and content without the line numbers. */
function fileOf(text: string | null): { path: string | null; lines: CodeLine[] } | null {
  if (text === null) return null;
  const content = /<content>\n?([\s\S]*?)<\/content>/.exec(text);
  if (!content) return null;
  const path = /<path>([\s\S]*?)<\/path>/.exec(text)?.[1].trim() ?? null;
  const body = content[1].replace(/\n$/, "");
  return {
    path,
    lines: body.split("\n").map((line) => ({ sign: " ", text: line.replace(/^\s*\d+:\s?/, "") })),
  };
}

const SUB = "px-2 pt-1 text-[11px] text-muted-foreground";

/** One call's body: its raw arguments, its diff, its file or its result. */
function CallBody({ tool, wrap, raw }: { tool: ToolStat; wrap: boolean; raw: boolean }) {
  if (raw) {
    return (
      <>
        <div className={SUB}>{t("stats.statisticsView.rawArguments")}</div>
        <CodeBlock lines={plain(JSON.stringify(tool.args, null, 2))} wrap />
      </>
    );
  }
  if ((tool.name === "edit" || tool.name === "write") && tool.diff) {
    const lines = diffLines(tool.diff);
    if (lines.length > 0) {
      return (
        <>
          <div className={SUB}>{t("stats.statisticsView.change")}</div>
          <CodeBlock lines={lines} wrap={wrap} />
        </>
      );
    }
  }
  const file = tool.name === "read" ? fileOf(tool.output) : null;
  if (file) {
    return (
      <>
        <div className={SUB}>
          {t("stats.statisticsView.fileLines", {
            file: file.path ?? t("stats.statisticsView.file"),
            count: file.lines.length.toLocaleString(),
          })}
        </div>
        <CodeBlock lines={file.lines} wrap={wrap} />
      </>
    );
  }
  if (!tool.output) {
    return (
      <span className="block px-2 py-1.5 text-[11px] text-muted-foreground">
        {t("stats.statisticsView.thisCallLeftNoText")}
      </span>
    );
  }
  return (
    <>
      {tool.truncated && (
        <div className={SUB}>
          {t("stats.statisticsView.tooLongOnlyTheFirst", {
            value: tool.output.length.toLocaleString(),
          })}
        </div>
      )}
      <CodeBlock lines={plain(tool.output)} wrap={wrap} />
    </>
  );
}

const CHIP =
  "mr-2 inline-flex h-[19px] items-center rounded-[2px] border-[0.5px] bg-muted px-1.5 text-[10px] aria-pressed:border-blue-600";

function CallBlock({ tool, wrap }: { tool: ToolStat; wrap: boolean }) {
  const [raw, setRaw] = useState(false);
  const pretty = JSON.stringify(tool.args, null, 2);
  const { copied, copy } = useCopy(raw ? pretty : (tool.output ?? ""));
  const meta = [
    t("stats.statisticsView.charsCount", { count: tool.chars.toLocaleString() }),
    t("stats.statisticsView.linesCount", { count: tool.lines.toLocaleString() }),
    ...(tool.ms === null ? [] : [formatMs(tool.ms)]),
  ];
  return (
    <div className="overflow-hidden rounded-lg border bg-muted/40 text-xs">
      <div className="flex items-center gap-1 border-b px-2 py-1.5">
        <span className={cn("font-medium", toolText(tool.name))}>{tool.name}</span>
        {tool.hint && <span className="truncate">{tool.hint}</span>}
        <span className="shrink-0 text-muted-foreground tabular-nums">· {meta.join(" · ")}</span>
        {tool.isError && <FailedPill count={1} />}
        <button
          type="button"
          className={cn(CHIP, "ml-1 shrink-0")}
          title={t("stats.statisticsView.showTheRawJsonArguments")}
          aria-pressed={raw}
          onClick={() => setRaw((value) => !value)}
        >
          {"{}"}
        </button>
        <button
          type="button"
          onClick={copy}
          title={t("stats.statisticsView.copyThisText")}
          className="ml-auto shrink-0 text-muted-foreground hover:text-foreground"
        >
          {copied ? t("common.copied") : t("common.copy")}
        </button>
      </div>
      <CallBody tool={tool} wrap={wrap} raw={raw} />
    </div>
  );
}

function StepDetails({ step }: { step: StepStat }) {
  const [wrap, setWrap] = useState(false);
  const total = step.tools.reduce((a, t) => a + t.chars, 0);
  const answer = step.answer?.slice(0, TEXT_LIMIT) ?? null;
  const listed = step.tools.slice(0, CALL_LIMIT);
  return (
    <section
      aria-label={t("stats.statisticsView.stepDetails", { step: step.step })}
      className="flex flex-col gap-3 py-2 pl-6"
    >
      {answer && (
        <div className="flex flex-col gap-1">
          <p className="text-xs font-medium">
            {t("stats.statisticsView.answer")}{" "}
            <span className="font-normal text-muted-foreground">
              {t("stats.statisticsView.chars", { value: answer.length.toLocaleString() })}
            </span>
          </p>
          <Markdown text={answer} className="text-xs leading-5" />
          {step.answer && step.answer.length > TEXT_LIMIT && (
            <p className="text-[11px] text-muted-foreground">
              {t("stats.statisticsView.answerIsLongOnlyThe")}
            </p>
          )}
        </div>
      )}
      {step.tools.length > 0 && (
        <div className="flex flex-col gap-2">
          <div className="flex items-center justify-between">
            <p className="text-xs font-medium">
              {t("stats.statisticsView.toolCallsCount", { count: step.tools.length })}
              {total > 0 && (
                <span className="font-normal text-muted-foreground">
                  {" "}
                  {t("stats.statisticsView.chars", { value: total.toLocaleString() })}
                </span>
              )}
            </p>
            <button
              type="button"
              className={CHIP}
              title={t("stats.statisticsView.wrapLongLinesInsteadOf")}
              aria-pressed={wrap}
              onClick={() => setWrap((value) => !value)}
            >
              {t("stats.statisticsView.wrap")}
            </button>
          </div>
          {listed.map((tool) => (
            <CallBlock key={tool.callId} tool={tool} wrap={wrap} />
          ))}
          {step.tools.length > listed.length && (
            <p className="text-[11px] text-muted-foreground">
              {t("stats.statisticsView.moreCallsAreNotListed", {
                value: step.tools.length - listed.length,
                CALL_LIMIT,
              })}
            </p>
          )}
        </div>
      )}
    </section>
  );
}

function EventRow({ event }: { event: EventStat }) {
  const dash = <Dash />;
  return (
    <tr
      className="text-xs text-muted-foreground"
      title={t("stats.statisticsView.nonStepEventRowsRequest")}
    >
      <td className="py-1 pl-[22px]! shadow-[inset_2px_0_0_var(--color-border)]">
        {event.label}
        {event.at !== null && <span className="block">{formatClock(event.at)}</span>}
      </td>
      <td>{event.subject}</td>
      <td>{event.detail}</td>
      {Array.from({ length: 8 }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: fixed empty cells
        <td key={i}>{dash}</td>
      ))}
    </tr>
  );
}

interface Switches {
  basis: Basis;
  events: boolean;
  delta: boolean;
}

/** The rows of one turn: its total, then (unless folded) its steps,
 * opened steps' details and, when shown, its event rows. */
function TurnRows({
  turn,
  longestTurn,
  folded,
  onToggle,
  openSteps,
  onToggleStep,
  switches,
}: {
  turn: TurnStat;
  longestTurn: number;
  folded: boolean;
  onToggle: () => void;
  openSteps: Set<string>;
  onToggleStep: (key: string) => void;
  switches: Switches;
}) {
  const totals = turnTotals(turn, switches.basis);
  const timings = turn.steps.map(stepTiming);
  const longestStep = Math.max(0, ...timings.map((t) => t.totalMs ?? 0));
  let previousContext: number | null = null;
  let previousEnd: number | null = null;
  return (
    <>
      <tr
        className="cursor-pointer border-t align-top hover:bg-muted/40"
        onClick={onToggle}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggle();
          }
        }}
        aria-expanded={!folded}
      >
        <td className="py-1.5 font-semibold whitespace-normal!">
          {t("stats.statisticsView.turnNumber", { turn: turn.turn })}
          {turn.startedAt !== null && (
            <span
              className="font-normal text-muted-foreground"
              title={t("stats.statisticsView.thisTurnStartedAt", {
                value: formatClockMs(turn.startedAt, true),
              })}
            >
              {" · "}
              {formatClockMs(turn.startedAt, false)}
            </span>
          )}
          <Markers state={turn.state} usage={totals.usage} />
        </td>
        <td className="py-1.5" title={turn.trigger ?? undefined}>
          {turn.trigger ?? <Dash />}
        </td>
        <td className="py-2">
          <Tally turn={turn} />
        </td>
        <td>{totals.context === null ? <Dash /> : formatKTokens(totals.context)}</td>
        <td>{totals.output === null ? <Dash /> : formatKTokens(totals.output)}</td>
        <td>
          <CacheCell usage={totals.usage} />
        </td>
        <td>{ms(totals.firstTokenMs)}</td>
        <td>{ms(totals.modelMs)}</td>
        <td>{tps(totals.tps)}</td>
        <td>{ms(totals.toolMs)}</td>
        <td>
          <TimeBar timing={totals} longest={longestTurn} startedAt={turn.startedAt} />
        </td>
      </tr>
      {!folded &&
        turn.rows.map((r) => {
          if (r.kind === "event") {
            return switches.events ? (
              <EventRow
                key={`e-${r.event.label}-${r.event.at}-${r.event.subject}`}
                event={r.event}
              />
            ) : null;
          }
          const step = r.step;
          const timing = stepTiming(step);
          const context = step.usage ? contextTokens(step.usage) : null;
          const delta =
            switches.delta && context !== null && previousContext !== null
              ? context - previousContext
              : null;
          if (context !== null) previousContext = context;
          const gapMs =
            previousEnd !== null && step.startedAt !== null && step.startedAt > previousEnd
              ? step.startedAt - previousEnd
              : null;
          if (step.endedAt !== null) previousEnd = step.endedAt;
          const key = `${turn.turn}-${step.step}`;
          const open = openSteps.has(key);
          return (
            <StepRows
              key={key}
              step={step}
              timing={timing}
              context={context}
              delta={delta}
              longest={longestStep}
              gapMs={gapMs}
              open={open}
              onToggle={() => onToggleStep(key)}
            />
          );
        })}
    </>
  );
}

function StepRows({
  step,
  timing,
  context,
  delta,
  longest,
  gapMs,
  open,
  onToggle,
}: {
  step: StepStat;
  timing: Timing;
  context: number | null;
  delta: number | null;
  longest: number;
  gapMs: number | null;
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <>
      <tr
        className="cursor-pointer align-top text-xs hover:bg-muted/40"
        onClick={onToggle}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggle();
          }
        }}
        aria-expanded={open}
      >
        <td
          className="h-[30px] pl-[22px]! text-muted-foreground shadow-[inset_2px_0_0_var(--color-border)]"
          title={t("stats.statisticsView.clickThisRowToExpand")}
        >
          {t("stats.statisticsView.stepNumber", { step: step.step })}{" "}
          <span className="text-muted-foreground">
            {open ? t("stats.statisticsView.hide") : t("stats.statisticsView.details")}
          </span>
          <Markers usage={step.usage} />
        </td>
        <td className="tabular-nums text-muted-foreground">
          {step.startedAt === null ? <Dash /> : formatClockMs(step.startedAt, true)}
        </td>
        <td>
          <StepExecution step={step} />
        </td>
        <td className="tabular-nums">
          {context === null ? (
            <Dash />
          ) : (
            <>
              {formatKTokens(context)}
              {delta !== null && (
                <span className="text-muted-foreground">
                  {delta >= 0 ? "+" : "−"}
                  {formatKTokens(Math.abs(delta))}
                </span>
              )}
            </>
          )}
        </td>
        <td>{step.usage ? formatKTokens(step.usage.output) : <Dash />}</td>
        <td>
          <CacheCell usage={step.usage} />
        </td>
        <td>{ms(timing.firstTokenMs)}</td>
        <td>{ms(timing.modelMs)}</td>
        <td>{tps(timing.tps)}</td>
        <td>{ms(timing.toolMs)}</td>
        <td>
          <TimeBar timing={timing} longest={longest} startedAt={step.startedAt} gapMs={gapMs} />
        </td>
      </tr>
      {open && (
        <tr>
          <td
            colSpan={COLUMNS.length}
            className="pt-1.5 pr-2 pb-3 pl-[22px]! whitespace-normal! shadow-[inset_2px_0_0_var(--color-border)]"
          >
            <StepDetails step={step} />
          </td>
        </tr>
      )}
    </>
  );
}

/** The whole session's figures from its full log. No whole-session wall
 * time exists, so its total time is model time plus tool time. */
function TotalRow({ stats }: { stats: SessionStats }) {
  const prompt = contextTokens(stats.usage);
  const totalMs = stats.model_ms + stats.tool_ms;
  const firstTokenMs = stats.ttft_steps > 0 ? stats.ttft_ms : null;
  const timing: Timing = {
    firstTokenMs,
    generationMs: stats.decode_ms,
    modelMs: stats.model_ms,
    toolMs: stats.tool_ms,
    totalMs,
    otherMs: 0,
    tps: stats.decode_ms > 0 ? stats.decode_tokens / (stats.decode_ms / 1000) : null,
  };
  return (
    <tr
      className="border-t text-xs font-medium"
      title={t("stats.statisticsView.totalsForTheCompleteSession")}
    >
      <td colSpan={2} className="py-2">
        {t("stats.statisticsView.wholeSessionTotal")}
        <span className="font-normal text-muted-foreground">
          {" "}
          {t("stats.statisticsView.turnsSteps", { turns: stats.turns, steps: stats.steps })}
        </span>
      </td>
      <td />
      <td>{formatKTokens(prompt)}</td>
      <td>{formatKTokens(stats.usage.output)}</td>
      <td>
        <CacheCell usage={stats.usage} />
      </td>
      <td>{ms(firstTokenMs)}</td>
      <td>{formatMs(stats.model_ms)}</td>
      <td>{tps(timing.tps)}</td>
      <td>{formatMs(stats.tool_ms)}</td>
      <td>
        <TimeBar timing={timing} longest={totalMs} />
      </td>
    </tr>
  );
}

function Toggle({
  id,
  label,
  checked,
  onChange,
}: {
  id: string;
  label: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <span className="flex items-center gap-2">
      <Label htmlFor={id} className="text-xs font-normal">
        {label}
      </Label>
      <Switch id={id} checked={checked} onCheckedChange={onChange} />
    </span>
  );
}

/**
 * The Statistics tab: one row per turn expanding to its steps, with
 * context, output, cache hit, timing and a time bar for each, built from
 * the loaded events; the total row comes from the whole log.
 */
export default function StatisticsView({
  sessionId,
  refreshKey,
  events,
  hasOlder,
  loadingOlder,
  onLoadOlder,
}: {
  sessionId: string;
  refreshKey: string;
  events: SessionEnvelope[];
  hasOlder: boolean;
  loadingOlder: boolean;
  onLoadOlder: () => void;
}) {
  const turns = useMemo(() => buildStats(events), [events]);
  const stats = useSessionStats(sessionId, refreshKey);
  const [folded, setFolded] = useState<Set<number>>(new Set());
  const [openSteps, setOpenSteps] = useState<Set<string>>(new Set());
  const [basis, setBasis] = useState<Basis>("latest");
  const [showTotal, setShowTotal] = useState(false);
  const [showEvents, setShowEvents] = useState(false);
  const [showDelta, setShowDelta] = useState(false);

  const toggleIn = <T,>(set: Set<T>, value: T) => {
    const next = new Set(set);
    if (next.has(value)) next.delete(value);
    else next.add(value);
    return next;
  };
  const longestTurn = Math.max(0, ...turns.map((t) => turnTotals(t, basis).totalMs ?? 0));
  const steps = turns.reduce((a, t) => a + t.steps.length, 0);
  const anyFolded = folded.size > 0;

  return (
    <section
      aria-label={t("stats.statisticsView.statistics")}
      className="flex min-h-0 w-full min-w-0 flex-1 flex-col gap-3"
    >
      <div className="min-h-0 flex-1 overflow-auto">
        <p className="py-2 text-center text-xs text-muted-foreground">
          {hasOlder ? (
            <Button variant="ghost" size="sm" disabled={loadingOlder} onClick={onLoadOlder}>
              {loadingOlder
                ? t("stats.statisticsView.loadingEarlierTurns")
                : t("stats.statisticsView.loadEarlierTurns")}
            </Button>
          ) : (
            t("stats.statisticsView.beginningOfHistoryReached")
          )}
        </p>
        {turns.length === 0 ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            {t("stats.statisticsView.noTurnsYetStatisticsAppear")}
          </p>
        ) : (
          <table
            aria-label={t("stats.statisticsView.statistics")}
            className="w-full table-fixed border-collapse text-left text-xs tabular-nums [&_td]:overflow-hidden [&_td]:px-2 [&_td]:text-ellipsis [&_td]:whitespace-nowrap [&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:border-b [&_th]:bg-background [&_th]:px-2 [&_th]:py-1 [&_th]:align-bottom [&_th]:leading-tight [&_th]:font-medium"
          >
            <colgroup>
              {COLUMNS.map((c) => (
                <col key={c.label} style={{ width: c.width }} />
              ))}
            </colgroup>
            <thead className="text-muted-foreground">
              <tr>
                {COLUMNS.map((c) => (
                  <th key={c.label} title={t(c.hint)}>
                    {t(c.label)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {turns.map((turn) => (
                <TurnRows
                  key={turn.turn}
                  turn={turn}
                  longestTurn={longestTurn}
                  folded={folded.has(turn.turn)}
                  onToggle={() => setFolded((all) => toggleIn(all, turn.turn))}
                  openSteps={openSteps}
                  onToggleStep={(key) => setOpenSteps((all) => toggleIn(all, key))}
                  switches={{ basis, events: showEvents, delta: showDelta }}
                />
              ))}
            </tbody>
            {showTotal && stats && (
              <tfoot>
                <TotalRow stats={stats} />
              </tfoot>
            )}
          </table>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 border-t pt-3 text-xs">
        <span className="text-muted-foreground">
          {t("stats.statisticsView.turnsSteps2", { count: turns.length, steps })}
        </span>
        <Toggle
          id="stats-total"
          label={t("stats.statisticsView.showTotalRow")}
          checked={showTotal}
          onChange={setShowTotal}
        />
        <Toggle
          id="stats-events"
          label={t("stats.statisticsView.showEventRows")}
          checked={showEvents}
          onChange={setShowEvents}
        />
        <Toggle
          id="stats-delta"
          label={t("stats.statisticsView.showContextDelta")}
          checked={showDelta}
          onChange={setShowDelta}
        />
        <span className="flex items-center gap-2">
          <span className="text-muted-foreground">{t("stats.statisticsView.contextBasis")}</span>
          <ToggleGroup
            type="single"
            size="sm"
            variant="outline"
            value={basis}
            onValueChange={(value) => value && setBasis(value as Basis)}
          >
            <ToggleGroupItem value="latest">{t("stats.statisticsView.latest")}</ToggleGroupItem>
            <ToggleGroupItem value="cumulative">
              {t("stats.statisticsView.cumulative")}
            </ToggleGroupItem>
          </ToggleGroup>
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="ml-auto"
          onClick={() => setFolded(anyFolded ? new Set() : new Set(turns.map((t) => t.turn)))}
        >
          {anyFolded ? t("stats.statisticsView.expandAll") : t("stats.statisticsView.collapseAll")}
        </Button>
      </div>
    </section>
  );
}
