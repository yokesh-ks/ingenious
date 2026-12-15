import { CalendarClockIcon, PlusIcon } from "lucide-react";
import { useEffect, useState } from "react";
import type { CreateScheduleRequest, Schedule } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { NoProviderPrompt } from "@/features/sandbox/components/NewSessionForm";
import { useModelCatalog } from "@/features/sandbox/hooks/use-model-catalog";
import { describeModel } from "@/lib/models";
import { schedulesApi } from "../api/schedules";
import { describeRule, formatWhen } from "../model/rules";
import RunHistory from "./RunHistory";
import ScheduleForm from "./ScheduleForm";

/** The rail's Scheduled section: every schedule with its repeat rule and its
 * next run time, and a form to create one (PRD §6.2 Scheduled chats). */
export default function SchedulesPage() {
  const { catalog, error: catalogError } = useModelCatalog();
  const [schedules, setSchedules] = useState<Schedule[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [historyOf, setHistoryOf] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    schedulesApi.list().then(
      (found) => !cancelled && setSchedules(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const create = (body: CreateScheduleRequest) => {
    setSaving(true);
    setSaveError(null);
    schedulesApi
      .create(body)
      .then(
        (created) => {
          setSchedules((all) => [...(all ?? []), created]);
          setCreating(false);
        },
        (err: Error) => setSaveError(err.message),
      )
      .finally(() => setSaving(false));
  };

  const noProvider = catalog && (!catalog.default || catalog.providers.length === 0);

  return (
    <main className="mx-auto flex w-full max-w-3xl flex-col gap-4 px-4 py-6">
      <div className="flex items-center justify-between gap-2">
        <div>
          <h2 className="text-xl font-semibold">Scheduled</h2>
          <p className="text-sm text-muted-foreground">
            Each run starts a new chat in Full-auto mode inside the sandbox.
          </p>
        </div>
        {!creating && catalog && !noProvider && (
          <Button size="sm" onClick={() => setCreating(true)}>
            <PlusIcon aria-hidden />
            New schedule
          </Button>
        )}
      </div>
      {catalogError && <p className="text-sm text-destructive">{catalogError}</p>}
      {noProvider && <NoProviderPrompt />}
      {creating && catalog && (
        <ScheduleForm
          catalog={catalog}
          onSubmit={create}
          onCancel={() => {
            setCreating(false);
            setSaveError(null);
          }}
          saving={saving}
          error={saveError}
        />
      )}
      {error && <p className="text-sm text-destructive">{error}</p>}
      {!error && !schedules && <p className="text-sm text-muted-foreground">Loading schedules…</p>}
      {schedules?.length === 0 && !creating && (
        <div className="flex flex-col items-center gap-2 py-10 text-center text-sm text-muted-foreground">
          <CalendarClockIcon aria-hidden className="size-8" />
          No schedules yet. Create one to run a prompt as a new chat at set times.
        </div>
      )}
      {schedules && schedules.length > 0 && (
        <ul aria-label="Schedules" className="flex flex-col gap-2">
          {schedules.map((schedule) => (
            <li key={schedule.id} className="flex flex-col gap-1 rounded-lg border p-3">
              <p className="flex items-center gap-2 text-sm font-medium">
                <span className="truncate">{schedule.name}</span>
                {schedule.paused && <Badge variant="secondary">Paused</Badge>}
              </p>
              <p className="line-clamp-2 text-xs text-muted-foreground">{schedule.prompt}</p>
              <p className="text-xs text-muted-foreground">
                {describeRule(schedule.rule)} · {describeModel(schedule.model, catalog).model}
              </p>
              <div className="flex items-center justify-between gap-2">
                <p className="text-xs">
                  {schedule.next_run_at === null ? (
                    "No next run while paused"
                  ) : (
                    <>
                      Next run{" "}
                      <time dateTime={new Date(schedule.next_run_at).toISOString()}>
                        {formatWhen(schedule.next_run_at)}
                      </time>
                    </>
                  )}
                </p>
                <Button
                  variant="ghost"
                  size="sm"
                  aria-expanded={historyOf === schedule.id}
                  aria-label={`Run history of ${schedule.name}`}
                  onClick={() => setHistoryOf(historyOf === schedule.id ? null : schedule.id)}
                >
                  History
                </Button>
              </div>
              {historyOf === schedule.id && <RunHistory scheduleId={schedule.id} />}
            </li>
          ))}
        </ul>
      )}
    </main>
  );
}
