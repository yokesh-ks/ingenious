import { FileIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type { ScheduleRun, ScheduleRunStatus } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { type MessageKey, t } from "@/i18n";
import { Link } from "@/lib/router";
import { schedulesApi } from "../api/schedules";
import { formatDue, formatDuration, formatWhen } from "../model/rules";

const STATUS: Record<ScheduleRunStatus, { label: MessageKey; tone: string }> = {
  running: { label: "scheduled.runStatus.running", tone: "text-foreground" },
  completed: {
    label: "scheduled.runStatus.completed",
    tone: "text-emerald-600 dark:text-emerald-400",
  },
  failed: { label: "scheduled.runStatus.failed", tone: "text-destructive" },
  interrupted: { label: "scheduled.runStatus.stopped", tone: "text-amber-600 dark:text-amber-400" },
  skipped: { label: "scheduled.runStatus.skipped", tone: "text-muted-foreground" },
};

/** How often the history looks again while a run is going. */
const POLL_MS = 3000;

/** A schedule's runs, newest first: each with its status, when it started,
 * how long it took, a link to its chat and the result files it presented
 * (PRD §6.2 Scheduled chats). */
export default function RunHistory({ scheduleId }: { scheduleId: string }) {
  const [runs, setRuns] = useState<ScheduleRun[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(
    () =>
      schedulesApi.runs(scheduleId).then(
        (found) => {
          setRuns(found);
          setError(null);
        },
        (err: Error) => setError(err.message),
      ),
    [scheduleId],
  );

  useEffect(() => {
    load();
  }, [load]);

  const running = runs?.some((run) => run.status === "running") ?? false;
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(load, POLL_MS);
    return () => window.clearInterval(timer);
  }, [running, load]);

  if (error) return <p className="text-xs text-destructive">{error}</p>;
  if (!runs)
    return <p className="text-xs text-muted-foreground">{t("scheduled.runHistory.loadingRuns")}</p>;
  if (runs.length === 0)
    return <p className="text-xs text-muted-foreground">{t("scheduled.runHistory.noRunsYet")}</p>;

  return (
    <ol
      aria-label={t("scheduled.runHistory.runHistory")}
      className="flex flex-col divide-y rounded-md border"
    >
      {runs.map((run) => (
        <RunRow key={run.id} run={run} />
      ))}
    </ol>
  );
}

function RunRow({ run }: { run: ScheduleRun }) {
  const status = STATUS[run.status];
  return (
    <li className="flex flex-col gap-1 px-3 py-2 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span className={`font-medium ${status.tone}`}>{t(status.label)}</span>
        <time dateTime={new Date(run.started_at).toISOString()}>{formatWhen(run.started_at)}</time>
        {run.late && (
          <Badge variant="secondary">
            {t("scheduled.runHistory.lateDue", { value: formatDue(run.due_at, run.started_at) })}
          </Badge>
        )}
        {run.finished_at !== null && run.status !== "skipped" && (
          <span className="text-muted-foreground">
            {t("scheduled.runHistory.took", {
              value: formatDuration(run.finished_at - run.started_at),
            })}
          </span>
        )}
        {run.session_id && (
          <Button asChild variant="link" size="sm" className="h-auto p-0 text-xs">
            <Link to={`/chats/${encodeURIComponent(run.session_id)}`}>
              {t("scheduled.runHistory.openChat")}
            </Link>
          </Button>
        )}
      </div>
      {run.error && <p className="text-muted-foreground">{run.error}</p>}
      {run.files.length > 0 && (
        <ul aria-label={t("scheduled.runHistory.resultFiles")} className="flex flex-wrap gap-1">
          {run.files.map((file) => (
            <li key={file.path}>
              <Badge variant="outline" title={file.path}>
                <FileIcon aria-hidden />
                {file.name}
              </Badge>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
