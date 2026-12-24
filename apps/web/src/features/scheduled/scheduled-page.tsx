import { Link } from "@tanstack/react-router";
import { History, Pause, Pencil, Play, Plus, Square, Trash2, Zap } from "lucide-react";
import { useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { dateTime, number, relative, t } from "@/i18n";
import type { Schedule, ScheduleRule, ScheduleRun, ScheduleTarget, SessionModel } from "@/protocol";
import { formatMs } from "../insights/model";
import { useChatFolders } from "../session/api";
import { useModelCatalog } from "../session/composer/api";
import { useRuns, useSchedules, useTemplates } from "./api";
import { RuleEditor, ruleText } from "./rule";

const NO_FOLDER = "__none__";

function targetLabel(target: ScheduleTarget["kind"]): string {
  switch (target) {
    case "new":
      return t("scheduled.target.new");
    case "new_once":
      return t("scheduled.target.newOnce");
    case "session":
      return t("scheduled.target.session");
  }
}

function runStatus(run: ScheduleRun): string {
  switch (run.status) {
    case "running":
      return t("scheduled.runStatus.running");
    case "completed":
      return t("scheduled.runStatus.completed");
    case "failed":
      return t("scheduled.runStatus.failed");
    case "interrupted":
      return t("scheduled.runStatus.stopped");
    case "skipped":
      return t("scheduled.runStatus.skipped");
  }
}

function ScheduleForm({ editing, onDone }: { editing: Schedule | null; onDone: () => void }) {
  const schedules = useSchedules();
  const catalog = useModelCatalog();
  const folders = useChatFolders();
  const [name, setName] = useState(editing?.name ?? "");
  const [prompt, setPrompt] = useState(editing?.prompt ?? "");
  const [rule, setRule] = useState<ScheduleRule>(
    editing?.rule ?? { kind: "daily", hour: 9, minute: 0 },
  );
  const [model, setModel] = useState(
    editing ? `${editing.model.provider}/${editing.model.model}` : "",
  );
  const [folder, setFolder] = useState(editing?.folder_id ?? NO_FOLDER);
  const [target, setTarget] = useState<"new" | "new_once">(
    editing?.target.kind === "new_once" ? "new_once" : "new",
  );
  const models = (catalog.data?.providers ?? []).flatMap((p) =>
    p.models.map((m) => ({
      key: `${p.id}/${m.id}`,
      label: `${p.name} · ${m.name}`,
      provider: p.id,
      model: m.id,
    })),
  );
  const fallback = catalog.data?.default ?? null;
  const pickedModel = (): SessionModel | null => {
    const picked = models.find((m) => m.key === model);
    if (picked)
      return {
        provider: picked.provider,
        model: picked.model,
        effort: editing?.model.effort ?? fallback?.effort ?? "medium",
      };
    return editing?.model ?? fallback;
  };
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    const chosen = pickedModel();
    if (!name.trim() || !prompt.trim() || !chosen) return;
    const body = {
      name: name.trim(),
      prompt,
      rule,
      model: chosen,
      folder_id: folder === NO_FOLDER ? null : folder,
      ...(editing?.target.kind === "session" ? {} : { target: { kind: target } }),
    };
    if (editing) schedules.update.mutate({ id: editing.id, body }, { onSuccess: onDone });
    else schedules.create.mutate(body, { onSuccess: onDone });
  };
  return (
    <form
      onSubmit={submit}
      aria-label={
        editing
          ? t("scheduled.scheduleForm.edit", { name: editing.name })
          : t("scheduled.scheduleForm.newSchedule")
      }
      className="flex max-w-3xl flex-col gap-3 rounded-lg border border-line p-4"
    >
      <Input
        aria-label={t("bots.name")}
        placeholder={t("bots.name")}
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <Textarea
        aria-label={t("scheduled.scheduleForm.prompt")}
        placeholder={t("scheduled.scheduleForm.prompt")}
        rows={4}
        value={prompt}
        onChange={(e) => setPrompt(e.target.value)}
      />
      <RuleEditor id="schedule" rule={rule} onChange={setRule} />
      <div className="flex flex-wrap gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="schedule-model" className="text-xs text-ink-muted">
            {t("bots.defaultModel")}
          </Label>
          <Select value={model || undefined} onValueChange={setModel}>
            <SelectTrigger id="schedule-model" className="w-64">
              <SelectValue
                placeholder={
                  fallback ? `${fallback.provider} · ${fallback.model}` : t("bots.noModels")
                }
              />
            </SelectTrigger>
            <SelectContent>
              {models.map((m) => (
                <SelectItem key={m.key} value={m.key}>
                  {m.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="schedule-folder" className="text-xs text-ink-muted">
            {t("scheduled.scheduleForm.chatFolder")}
          </Label>
          <Select value={folder} onValueChange={setFolder}>
            <SelectTrigger id="schedule-folder" className="w-56">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={NO_FOLDER}>{t("scheduled.scheduleForm.noFolder")}</SelectItem>
              {(folders.data ?? []).map((f) => (
                <SelectItem key={f.id} value={f.id}>
                  {f.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        {editing?.target.kind !== "session" && (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="schedule-target" className="text-xs text-ink-muted">
              {t("scheduled.scheduleForm.deliverInto")}
            </Label>
            <Select value={target} onValueChange={(v) => setTarget(v as "new" | "new_once")}>
              <SelectTrigger id="schedule-target" className="w-56">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="new">{targetLabel("new")}</SelectItem>
                <SelectItem value="new_once">{targetLabel("new_once")}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        )}
      </div>
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={!name.trim() || !prompt.trim()}>
          {editing ? t("wiki.save") : t("scheduled.scheduleForm.createSchedule")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.panel.cancel")}
        </Button>
      </div>
    </form>
  );
}

const runColumns = dataColumns<ScheduleRun>();
const runColumnList = [
  runColumns.accessor("started_at", {
    header: t("web.scheduled.started"),
    cell: (c) => (
      <span className="flex flex-col">
        <span>{dateTime(c.getValue())}</span>
        {c.row.original.late && (
          <span className="text-xs text-decide">
            {t("scheduled.runHistory.lateDue", { value: dateTime(c.row.original.due_at) })}
          </span>
        )}
      </span>
    ),
  }),
  runColumns.accessor((r) => r.status, {
    id: "status",
    header: t("trajectory.recordInspector.status"),
    cell: (c) => (
      <span
        className={
          c.getValue() === "failed"
            ? "text-fault"
            : c.getValue() === "running"
              ? "text-live"
              : undefined
        }
      >
        {runStatus(c.row.original)}
        {c.row.original.error ? `: ${c.row.original.error}` : ""}
      </span>
    ),
  }),
  runColumns.accessor((r) => (r.finished_at ? r.finished_at - r.started_at : -1), {
    id: "took",
    header: t("web.scheduled.took"),
    cell: (c) => (c.getValue() >= 0 ? formatMs(c.getValue(), number) : ""),
  }),
  runColumns.accessor((r) => r.files.map((f) => f.name).join(", "), {
    id: "files",
    header: t("scheduled.runHistory.resultFiles"),
  }),
  runColumns.display({
    id: "chat",
    cell: (c) =>
      c.row.original.session_id ? (
        <Link
          to="/chats/$sessionId"
          params={{ sessionId: c.row.original.session_id }}
          className="text-cobalt hover:underline"
        >
          {t("scheduled.runHistory.openChat")}
        </Link>
      ) : null,
  }),
];

function RunHistory({ schedule }: { schedule: Schedule }) {
  const runs = useRuns(schedule.id);
  return (
    <section
      aria-label={t("scheduled.schedulesPage.runHistoryOf", { name: schedule.name })}
      className="border-t border-line pt-3"
    >
      <DataTable
        data={runs.data ?? []}
        columns={runColumnList}
        getRowId={(r) => r.id}
        label={t("scheduled.runHistory.runHistory")}
        loading={runs.isPending}
        empty={t("scheduled.runHistory.noRunsYet")}
        facets={[
          {
            columnId: "status",
            title: t("trajectory.recordInspector.status"),
            options: (["running", "completed", "failed", "interrupted", "skipped"] as const).map(
              (value) => ({
                value,
                label: runStatus({ status: value } as ScheduleRun),
              }),
            ),
          },
        ]}
        pageSizes={[25, 50]}
      />
    </section>
  );
}

function nextRun(schedule: Schedule): string {
  if (schedule.state === "ended") return t("scheduled.schedulesPage.noMoreRuns");
  if (schedule.paused) return t("scheduled.schedulesPage.noNextRunWhilePaused");
  return schedule.next_run_at
    ? `${relative(schedule.next_run_at)} · ${dateTime(schedule.next_run_at)}`
    : t("scheduled.schedulesPage.noMoreRuns");
}

function Row({ schedule, onEdit }: { schedule: Schedule; onEdit: () => void }) {
  const schedules = useSchedules();
  const [history, setHistory] = useState(false);
  const ended = schedule.state === "ended";
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex flex-wrap items-start gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex items-center gap-2">
            <h3 className="font-medium">{schedule.name}</h3>
            {schedule.paused && (
              <Badge variant="secondary">{t("scheduled.schedulesPage.paused")}</Badge>
            )}
            {ended && <Badge variant="outline">{t("scheduled.schedulesPage.ended")}</Badge>}
          </div>
          <span className="text-sm text-ink-muted">{ruleText(schedule.rule)}</span>
          <span className="text-xs text-ink-faint">
            {t("scheduled.schedulesPage.nextRun")}: {nextRun(schedule)}
          </span>
        </div>
        <div className="flex flex-wrap gap-1">
          {!ended && (
            <Button
              size="sm"
              variant="outline"
              className="gap-1.5"
              aria-label={t("scheduled.schedulesPage.runNow", { name: schedule.name })}
              onClick={() => schedules.run.mutate(schedule.id)}
            >
              <Zap aria-hidden />
              {t("scheduled.schedulesPage.runNow2")}
            </Button>
          )}
          {!ended && (
            <Button
              size="sm"
              variant="outline"
              className="gap-1.5"
              aria-label={
                schedule.paused
                  ? t("scheduled.schedulesPage.resume", { name: schedule.name })
                  : t("scheduled.schedulesPage.pause", { name: schedule.name })
              }
              onClick={() =>
                schedules.setState.mutate({
                  id: schedule.id,
                  verb: schedule.paused ? "resume" : "pause",
                })
              }
            >
              {schedule.paused ? <Play aria-hidden /> : <Pause aria-hidden />}
              {schedule.paused
                ? t("scheduled.schedulesPage.resume2")
                : t("scheduled.schedulesPage.pause2")}
            </Button>
          )}
          {!ended && (
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t("scheduled.schedulesPage.end", { name: schedule.name })}
              onClick={() => schedules.setState.mutate({ id: schedule.id, verb: "end" })}
            >
              <Square />
            </Button>
          )}
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("scheduled.schedulesPage.edit", { name: schedule.name })}
            onClick={onEdit}
          >
            <Pencil />
          </Button>
          <Button
            size="icon-sm"
            variant={history ? "secondary" : "ghost"}
            aria-pressed={history}
            aria-label={
              history
                ? t("scheduled.schedulesPage.hideHistory")
                : t("scheduled.schedulesPage.history")
            }
            onClick={() => setHistory((h) => !h)}
          >
            <History />
          </Button>
          <AlertDialog>
            <AlertDialogTrigger asChild>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("scheduled.schedulesPage.delete", { name: schedule.name })}
              >
                <Trash2 />
              </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>
                  {t("scheduled.schedulesPage.deleteTheSchedule", { name: schedule.name })}
                </AlertDialogTitle>
                <AlertDialogDescription>
                  {t("scheduled.schedulesPage.itStopsRunningAndIts")}
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>{t("work.panel.cancel")}</AlertDialogCancel>
                <AlertDialogAction onClick={() => schedules.remove.mutate(schedule.id)}>
                  {t("work.panel.delete")}
                </AlertDialogAction>
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        </div>
      </div>
      {history && <RunHistory schedule={schedule} />}
    </li>
  );
}

/** Every schedule with its repeat rule and next run, and a form to create or edit one. */
export function ScheduledPage() {
  const schedules = useSchedules();
  const templates = useTemplates();
  const catalog = useModelCatalog();
  const [editing, setEditing] = useState<Schedule | "new" | null>(null);
  const list = schedules.list.data ?? [];
  const model = catalog.data?.default ?? null;
  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex items-start gap-3">
        <div className="flex flex-1 flex-col gap-1">
          <h1 className="text-xl font-medium">{t("scheduled.schedulesPage.scheduled")}</h1>
          <p className="max-w-2xl text-sm text-ink-muted">
            {t("scheduled.schedulesPage.eachRunStartsANew")}
          </p>
        </div>
        <Button size="sm" className="gap-1.5" onClick={() => setEditing("new")}>
          <Plus aria-hidden />
          {t("scheduled.schedulesPage.newSchedule")}
        </Button>
      </div>
      {editing && (
        <ScheduleForm
          key={editing === "new" ? "new" : editing.id}
          editing={editing === "new" ? null : editing}
          onDone={() => setEditing(null)}
        />
      )}
      {(templates.data ?? []).length > 0 && model && (
        <section aria-label={t("scheduled.templates.title")} className="flex flex-col gap-2">
          <h2 className="text-sm font-medium">{t("scheduled.templates.title")}</h2>
          <ul className="flex flex-wrap gap-2">
            {(templates.data ?? []).map((tp) => (
              <li
                key={tp.id}
                className="flex max-w-xs items-start gap-2 rounded-md border border-line p-3"
              >
                <span className="flex flex-1 flex-col gap-0.5">
                  <span className="text-sm font-medium">{tp.name}</span>
                  <span className="text-xs text-ink-muted">{tp.description}</span>
                </span>
                <Button
                  size="xs"
                  variant="outline"
                  aria-label={t("scheduled.templates.add", { name: tp.name })}
                  onClick={() => schedules.fromTemplate.mutate({ id: tp.id, model })}
                >
                  {t("scheduled.templates.add2")}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {schedules.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("scheduled.schedulesPage.loadingSchedules")}
        </p>
      ) : list.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {t("scheduled.schedulesPage.noSchedulesYetCreateOne")}
        </p>
      ) : (
        <ul
          aria-label={t("scheduled.schedulesPage.schedules")}
          className="flex max-w-4xl flex-col gap-3"
        >
          {list.map((s) => (
            <Row key={s.id} schedule={s} onEdit={() => setEditing(s)} />
          ))}
        </ul>
      )}
    </div>
  );
}
