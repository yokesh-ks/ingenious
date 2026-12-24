import { ChevronRight, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { Markdown } from "@/components/markdown/markdown";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Spinner } from "@/components/ui/spinner";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { VirtualList } from "@/components/virtual-list/virtual-list";
import { number, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { LiveSession } from "../session/use-live-session";
import { buildTrajectory, formatMs, matches, type TrajectoryRecord } from "./model";
import { useFullLog } from "./use-full-log";

const KINDS = ["user", "assistant", "tool", "system"] as const;
type Kind = (typeof KINDS)[number];

const tone: Record<Kind, string> = {
  system: "bg-surface-sunken text-ink-muted",
  user: "bg-cobalt-wash text-cobalt",
  assistant: "bg-done-wash text-done",
  tool: "bg-decide-wash text-decide",
};

function place(record: TrajectoryRecord): string | null {
  if (record.turn === null) return null;
  const turn = t("trajectory.recordInspector.turn", { turn: number(record.turn) });
  return record.step === null
    ? turn
    : t("trajectory.place", {
        turn,
        step: t("trajectory.recordInspector.step", { step: number(record.step) }),
      });
}

function headline(record: TrajectoryRecord): string {
  switch (record.kind) {
    case "system":
      return record.preview === "initial"
        ? t("trajectory.buildTrajectory.initialSystemPrompt")
        : t("trajectory.buildTrajectory.systemPromptUpdated");
    case "assistant":
      return record.preview || t("trajectory.buildTrajectory.toolCallOnly");
    case "tool":
      return record.preview
        ? `${record.tool?.name ?? ""} · ${record.preview}`
        : (record.tool?.name ?? "");
    default:
      return record.preview;
  }
}

function Pre({ children }: { children: string }) {
  return (
    <pre className="max-h-80 overflow-auto rounded-md bg-surface-sunken p-2 font-mono text-xs whitespace-pre-wrap">
      {children}
    </pre>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <h4 className="text-xs font-medium text-ink-muted">{title}</h4>
      {children}
    </div>
  );
}

function Details({ record }: { record: TrajectoryRecord }) {
  if (record.kind === "tool" && record.tool) {
    const state = record.tool.state;
    return (
      <div className="flex flex-col gap-3">
        <Section title={t("trajectory.recordInspector.status")}>
          <span className={cn("text-sm", state === "failed" && "text-fault")}>
            {t(`trajectory.recordInspector.${state}`)}
          </span>
        </Section>
        <Section title={t("trajectory.recordInspector.parameters")}>
          <Pre>{JSON.stringify(record.tool.args, null, 2)}</Pre>
        </Section>
        <Section title={t("trajectory.recordInspector.result")}>
          {record.tool.output === null ? (
            <p className="text-sm text-ink-muted">
              {t("trajectory.recordInspector.noResultCaptured")}
            </p>
          ) : (
            <Pre>{record.tool.output || t("trajectory.recordInspector.noOutput")}</Pre>
          )}
        </Section>
      </div>
    );
  }
  if (record.kind === "assistant") {
    const usage = record.usage;
    return (
      <div className="flex flex-col gap-3">
        {record.thinking ? (
          <Section title={t("trajectory.recordInspector.thinking")}>
            <Pre>{record.thinking}</Pre>
          </Section>
        ) : null}
        {record.answer ? (
          <Section title={t("trajectory.recordInspector.output")}>
            <div className="text-sm">
              <Markdown text={record.answer} />
            </div>
          </Section>
        ) : null}
        {record.calls && record.calls.length > 0 ? (
          <Section title={t("trajectory.recordInspector.toolCalls")}>
            <ul className="flex flex-col gap-1 font-mono text-xs">
              {record.calls.map((call) => (
                <li key={`${call.name}:${call.input}`} className="truncate">
                  {call.name} {call.input}
                </li>
              ))}
            </ul>
          </Section>
        ) : null}
        <Section title={t("trajectory.recordInspector.usage")}>
          {usage ? (
            <dl className="grid grid-cols-4 gap-2 text-sm">
              {(
                [
                  ["input", usage.input],
                  ["output", usage.output],
                  ["cached", usage.cache_read],
                  ["cacheCreated", usage.cache_write],
                ] as const
              ).map(([key, value]) => (
                <div key={key}>
                  <dt className="text-xs text-ink-muted">
                    {t(`trajectory.recordInspector.${key}`)}
                  </dt>
                  <dd className="tabular-nums">{number(value)}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="text-sm text-ink-muted">
              {t("trajectory.recordInspector.usageNotReported")}
            </p>
          )}
        </Section>
      </div>
    );
  }
  return record.kind === "user" ? (
    <div className="text-sm">
      <Markdown text={record.text} />
    </div>
  ) : (
    <Pre>{record.text || t("trajectory.recordInspector.noContent")}</Pre>
  );
}

function Row({
  record,
  open,
  onToggle,
}: {
  record: TrajectoryRecord;
  open: boolean;
  onToggle: () => void;
}) {
  const where = place(record);
  return (
    <div className="border-b border-line">
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className="flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-surface-raised"
      >
        <ChevronRight
          aria-hidden
          className={cn(
            "size-3.5 shrink-0 text-ink-faint transition-transform",
            open && "rotate-90",
          )}
        />
        <Badge variant="secondary" className={cn("shrink-0", tone[record.kind])}>
          {t(`trajectory.kind.${record.kind}`)}
        </Badge>
        <span
          className={cn("min-w-0 flex-1 truncate", record.tool?.state === "failed" && "text-fault")}
        >
          {headline(record)}
        </span>
        {where && <span className="shrink-0 text-xs text-ink-faint">{where}</span>}
        {record.durationMs !== null && (
          <span className="w-16 shrink-0 text-right text-xs tabular-nums text-ink-muted">
            {formatMs(record.durationMs, number)}
          </span>
        )}
      </button>
      {open && (
        <div className="px-9 pb-3">
          <Details record={record} />
        </div>
      )}
    </div>
  );
}

/** The Trajectory tab: every prompt, message, reply and tool call of the session, expandable. */
export function TrajectoryView({ session }: { session: LiveSession }) {
  const log = useFullLog(session);
  const records = useMemo(() => buildTrajectory(log.events), [log.events]);
  const [kinds, setKinds] = useState<string[]>([...KINDS]);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const shown = useMemo(
    () => records.filter((r) => kinds.includes(r.kind) && matches(r, query)),
    [records, kinds, query],
  );
  const toggle = (id: string) =>
    setOpen((now) => {
      const next = new Set(now);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  if (log.loading && records.length === 0) {
    return (
      <div role="status" className="grid flex-1 place-items-center gap-2 text-sm text-ink-muted">
        <span className="flex items-center gap-2">
          <Spinner />
          {t("trajectory.trajectoryView.loadingTrajectory")}
        </span>
      </div>
    );
  }
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2">
        <ToggleGroup
          type="multiple"
          size="sm"
          variant="outline"
          value={kinds}
          onValueChange={setKinds}
        >
          {KINDS.map((kind) => (
            <ToggleGroupItem key={kind} value={kind}>
              {t(`trajectory.kind.${kind}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="relative ml-auto w-56">
          <Search
            aria-hidden
            className="pointer-events-none absolute top-2 left-2 size-4 text-ink-faint"
          />
          <Input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("web.trajectory.search")}
            aria-label={t("web.trajectory.search")}
            className="h-8 pl-8"
          />
        </div>
      </div>
      {records.length === 0 ? (
        <p className="grid flex-1 place-items-center px-6 text-center text-sm text-ink-muted">
          {t("trajectory.trajectoryView.noRecordsYetTheTrajectory")}
        </p>
      ) : shown.length === 0 ? (
        <p className="grid flex-1 place-items-center text-sm text-ink-muted">
          {t("web.trajectory.noMatch")}
        </p>
      ) : (
        <VirtualList
          items={shown}
          getKey={(r) => r.id}
          estimateSize={37}
          label={t("session.sessionTabs.trajectory")}
          className="min-h-0 flex-1"
          renderItem={(record) => (
            <Row record={record} open={open.has(record.id)} onToggle={() => toggle(record.id)} />
          )}
        />
      )}
    </div>
  );
}
