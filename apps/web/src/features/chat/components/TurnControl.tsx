import { BrainIcon, ChevronDownIcon, ChevronUpIcon, SparklesIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import { type ChatTurn, formatDuration } from "../model/build-chat";
import { CATEGORY_ICONS } from "./category-icons";

/**
 * The line above a finished turn: the kinds of work it did, most frequent
 * first, and how it went. A completed turn folds its work under it; a
 * failed or stopped one stays open.
 */
export default function TurnControl({
  turn,
  folded,
  onToggle,
}: {
  turn: ChatTurn;
  folded: boolean;
  onToggle: () => void;
}) {
  const text = "font-mono text-xs tabular-nums text-muted-foreground";
  // A running turn shows its status below its rows instead.
  if (turn.status === "running") return null;
  const Icon = turn.activity ? CATEGORY_ICONS[turn.activity] : BrainIcon;
  const title = turn.title && (
    <span data-testid="turn-title" className="flex min-w-0 items-center gap-1.5 text-sm">
      <Icon aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate">{turn.title}</span>
    </span>
  );
  const separator = turn.title && <span aria-hidden>·</span>;
  // The project agent the turn ran as, when it was not the default one.
  const agent = turn.agent && (
    <>
      <span data-testid="turn-agent" className="shrink-0">
        {t("chat.turnControl.agent", { agent: turn.agent })}
      </span>
      <span aria-hidden>·</span>
    </>
  );
  const agentLabel = turn.agent ? t("chat.turnControl.agentLabel", { agent: turn.agent }) : "";
  if (turn.status === "failed" || turn.status === "stopped") {
    return (
      <p className={cn(text, "flex items-center gap-1.5")}>
        {title}
        {separator}
        {agent}
        <span className={cn(turn.status === "failed" && "text-destructive")}>
          {turn.status === "failed" ? t("chat.turnControl.failed") : t("chat.turnControl.stopped")}
        </span>
      </p>
    );
  }
  const label =
    turn.durationMs !== null
      ? t("chat.turnControl.completedIn", { duration: formatDuration(turn.durationMs) })
      : t("chat.turnControl.completed");
  if (!turn.collapsible) {
    return (
      <p className={cn(text, "flex items-center gap-1.5")}>
        {title}
        {separator}
        {agent}
        <span>{label}</span>
      </p>
    );
  }
  const Chevron = folded ? ChevronDownIcon : ChevronUpIcon;
  return (
    <button
      type="button"
      aria-expanded={!folded}
      aria-label={
        turn.title
          ? t("chat.turnControl.titledLabel", { title: turn.title, label: `${agentLabel}${label}` })
          : `${agentLabel}${label}`
      }
      onClick={onToggle}
      className={cn(
        text,
        "flex w-fit max-w-full items-center gap-1.5 rounded hover:text-foreground",
      )}
    >
      {title}
      {separator}
      {agent}
      <span className="shrink-0">{label}</span>
      <Chevron aria-hidden className="size-3.5 shrink-0" />
    </button>
  );
}

/** The line under a running turn's rows: how long it has been working. */
export function RunningStatus({
  startedAt,
  agent = null,
}: {
  startedAt: number | null;
  /** The project agent the turn runs as; `null` for the default agent. */
  agent?: string | null;
}) {
  const now = useNow();
  return (
    <p role="status" className="flex items-center gap-1 text-sm text-blue-600 dark:text-blue-400">
      <SparklesIcon aria-hidden className="size-3.5" />
      {agent ? t("chat.turnControl.agentDeepDiving", { agent }) : t("chat.turnControl.deepDiving")}
      {startedAt !== null &&
        t("chat.turnControl.forDuration", {
          duration: formatDuration(Math.max(0, now - startedAt)),
        })}
      <span aria-hidden className="animate-pulse">
        ···
      </span>
    </p>
  );
}

/** The current time, ticking each second. */
function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1_000);
    return () => clearInterval(timer);
  }, []);
  return now;
}
