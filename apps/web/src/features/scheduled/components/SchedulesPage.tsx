import { CalendarClockIcon, PlusIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ChatFolder, ModelCatalog, Schedule } from "@/api/types";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { NoProviderPrompt } from "@/features/sandbox/components/NewSessionForm";
import { useModelCatalog } from "@/features/sandbox/hooks/use-model-catalog";
import { t } from "@/i18n";
import { describeModel } from "@/lib/models";
import { schedulesApi } from "../api/schedules";
import { describeRule, formatWhen } from "../model/rules";
import RunHistory from "./RunHistory";
import ScheduleForm, { type ScheduleFormValues } from "./ScheduleForm";

/** The rail's Scheduled section: every schedule with its repeat rule and its
 * next run time, a form to create one, and actions to run, pause, resume,
 * edit or delete each (PRD §6.2 Scheduled chats). */
export default function SchedulesPage() {
  const { catalog, error: catalogError } = useModelCatalog();
  const [schedules, setSchedules] = useState<Schedule[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [historyOf, setHistoryOf] = useState<string | null>(null);
  /** Bumped to load the open history again after Run now. */
  const [historyVersion, setHistoryVersion] = useState(0);
  const [deleting, setDeleting] = useState<Schedule | null>(null);
  const [folders, setFolders] = useState<ChatFolder[]>([]);

  useEffect(() => {
    let cancelled = false;
    schedulesApi.list().then(
      (found) => !cancelled && setSchedules(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    // Without the folders the form only offers no folder.
    api.chatFolders().then(
      (found) => !cancelled && setFolders(found),
      () => {},
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const replace = (saved: Schedule) =>
    setSchedules((all) => (all ?? []).map((s) => (s.id === saved.id ? saved : s)));

  const save = (body: ScheduleFormValues) => {
    setSaving(true);
    setSaveError(null);
    const saved = editing
      ? schedulesApi.update(editing, body)
      : schedulesApi.create({ ...body, folder_id: body.folder_id ?? undefined });
    saved
      .then(
        (schedule) => {
          if (editing) replace(schedule);
          else setSchedules((all) => [...(all ?? []), schedule]);
          setCreating(false);
          setEditing(null);
        },
        (err: Error) => setSaveError(err.message),
      )
      .finally(() => setSaving(false));
  };

  const act = (work: Promise<unknown>) => {
    setActionError(null);
    work.catch((err: Error) => setActionError(err.message));
  };

  const runNow = (schedule: Schedule) =>
    act(
      schedulesApi.runNow(schedule.id).then(() => {
        setHistoryOf(schedule.id);
        setHistoryVersion((v) => v + 1);
      }),
    );

  const setPaused = (schedule: Schedule, paused: boolean) =>
    act(
      (paused ? schedulesApi.pause(schedule.id) : schedulesApi.resume(schedule.id)).then(replace),
    );

  const remove = (schedule: Schedule) => {
    setDeleting(null);
    act(
      schedulesApi
        .remove(schedule.id)
        .then(() => setSchedules((all) => (all ?? []).filter((s) => s.id !== schedule.id))),
    );
  };

  const closeForm = () => {
    setCreating(false);
    setEditing(null);
    setSaveError(null);
  };

  const noProvider = catalog && (!catalog.default || catalog.providers.length === 0);

  return (
    <main className="mx-auto flex w-full max-w-3xl flex-col gap-4 px-4 py-6">
      <div className="flex items-center justify-between gap-2">
        <div>
          <h2 className="text-xl font-semibold">{t("scheduled.schedulesPage.scheduled")}</h2>
          <p className="text-sm text-muted-foreground">
            {t("scheduled.schedulesPage.eachRunStartsANew")}
          </p>
        </div>
        {!creating && catalog && !noProvider && (
          <Button
            size="sm"
            onClick={() => {
              setEditing(null);
              setCreating(true);
            }}
          >
            <PlusIcon aria-hidden />
            {t("scheduled.schedulesPage.newSchedule")}
          </Button>
        )}
      </div>
      {catalogError && <p className="text-sm text-destructive">{catalogError}</p>}
      {noProvider && <NoProviderPrompt />}
      {creating && catalog && (
        <ScheduleForm
          catalog={catalog}
          folders={folders}
          onSubmit={save}
          onCancel={closeForm}
          saving={saving}
          error={saveError}
        />
      )}
      {actionError && (
        <p role="alert" className="text-sm text-destructive">
          {actionError}
        </p>
      )}
      {error && <p className="text-sm text-destructive">{error}</p>}
      {!error && !schedules && (
        <p className="text-sm text-muted-foreground">
          {t("scheduled.schedulesPage.loadingSchedules")}
        </p>
      )}
      {schedules?.length === 0 && !creating && (
        <div className="flex flex-col items-center gap-2 py-10 text-center text-sm text-muted-foreground">
          <CalendarClockIcon aria-hidden className="size-8" />
          {t("scheduled.schedulesPage.noSchedulesYetCreateOne")}
        </div>
      )}
      {schedules && schedules.length > 0 && (
        <ul aria-label={t("scheduled.schedulesPage.schedules")} className="flex flex-col gap-2">
          {schedules.map((schedule) =>
            editing === schedule.id && catalog ? (
              <li key={schedule.id}>
                <ScheduleForm
                  catalog={catalog}
                  folders={folders}
                  initial={schedule}
                  onSubmit={save}
                  onCancel={closeForm}
                  saving={saving}
                  error={saveError}
                />
              </li>
            ) : (
              <ScheduleItem
                key={schedule.id}
                schedule={schedule}
                catalog={catalog}
                historyOpen={historyOf === schedule.id}
                historyVersion={historyVersion}
                onToggleHistory={() => setHistoryOf(historyOf === schedule.id ? null : schedule.id)}
                onRunNow={() => runNow(schedule)}
                onPause={(paused) => setPaused(schedule, paused)}
                onEdit={() => {
                  setCreating(false);
                  setSaveError(null);
                  setEditing(schedule.id);
                }}
                onDelete={() => setDeleting(schedule)}
              />
            ),
          )}
        </ul>
      )}
      <AlertDialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("scheduled.schedulesPage.deleteTheSchedule", { name: deleting?.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("scheduled.schedulesPage.itStopsRunningAndIts")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={(event) => {
                event.preventDefault();
                if (deleting) remove(deleting);
              }}
            >
              {t("common.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </main>
  );
}

interface ScheduleItemProps {
  schedule: Schedule;
  catalog: ModelCatalog | null;
  historyOpen: boolean;
  historyVersion: number;
  onToggleHistory: () => void;
  onRunNow: () => void;
  onPause: (paused: boolean) => void;
  onEdit: () => void;
  onDelete: () => void;
}

/** One schedule: what it runs, when, and its actions. */
function ScheduleItem({
  schedule,
  catalog,
  historyOpen,
  historyVersion,
  onToggleHistory,
  onRunNow,
  onPause,
  onEdit,
  onDelete,
}: ScheduleItemProps) {
  const name = schedule.name;
  return (
    <li className="flex flex-col gap-2 rounded-lg border p-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <p className="flex items-center gap-2 text-sm font-medium">
            <span className="truncate">{name}</span>
            {schedule.paused && (
              <Badge variant="secondary">{t("scheduled.schedulesPage.paused")}</Badge>
            )}
          </p>
          <p className="line-clamp-2 text-xs text-muted-foreground">{schedule.prompt}</p>
          <p className="text-xs text-muted-foreground">
            {describeRule(schedule.rule)} · {describeModel(schedule.model, catalog).model}
          </p>
          <p className="text-xs">
            {schedule.next_run_at === null ? (
              t("scheduled.schedulesPage.noNextRunWhilePaused")
            ) : (
              <>
                {t("scheduled.schedulesPage.nextRun")}{" "}
                <time dateTime={new Date(schedule.next_run_at).toISOString()}>
                  {formatWhen(schedule.next_run_at)}
                </time>
              </>
            )}
          </p>
        </div>
        <div className="flex flex-wrap gap-1">
          <Button
            variant="outline"
            size="sm"
            aria-label={t("scheduled.schedulesPage.runNow", { name })}
            onClick={onRunNow}
          >
            {t("scheduled.schedulesPage.runNow2")}
          </Button>
          {schedule.paused ? (
            <Button
              variant="outline"
              size="sm"
              aria-label={t("scheduled.schedulesPage.resume", { name })}
              onClick={() => onPause(false)}
            >
              {t("scheduled.schedulesPage.resume2")}
            </Button>
          ) : (
            <Button
              variant="outline"
              size="sm"
              aria-label={t("scheduled.schedulesPage.pause", { name })}
              onClick={() => onPause(true)}
            >
              {t("scheduled.schedulesPage.pause2")}
            </Button>
          )}
          <Button
            variant="outline"
            size="sm"
            aria-label={t("scheduled.schedulesPage.edit", { name })}
            onClick={onEdit}
          >
            {t("common.edit")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            aria-label={t("scheduled.schedulesPage.delete", { name })}
            onClick={onDelete}
          >
            {t("common.delete")}
          </Button>
        </div>
      </div>
      <Button
        variant="ghost"
        size="sm"
        className="self-start"
        aria-expanded={historyOpen}
        aria-label={t("scheduled.schedulesPage.runHistoryOf", { name })}
        onClick={onToggleHistory}
      >
        {historyOpen
          ? t("scheduled.schedulesPage.hideHistory")
          : t("scheduled.schedulesPage.history")}
      </Button>
      {historyOpen && (
        <RunHistory key={`${schedule.id}-${historyVersion}`} scheduleId={schedule.id} />
      )}
    </li>
  );
}
