import { type FormEvent, useId, useState } from "react";
import type {
  ChatFolder,
  CreateScheduleRequest,
  ModelCatalog,
  Schedule,
  ScheduleRule,
  SessionModel,
} from "@/api/types";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { selectClass } from "@/features/sandbox/components/ModelFields";
import ModelPicker from "@/features/sandbox/components/ModelPicker";
import { type MessageKey, t, tCount } from "@/i18n";
import { clockTime, describeRule, weekdays } from "../model/rules";

type RuleKind = ScheduleRule["kind"];

/** The kinds this form edits. A schedule of another kind keeps its rule
 * as it is unless another kind is picked. */
const KINDS: { kind: RuleKind; label: MessageKey }[] = [
  { kind: "every", label: "scheduled.kind.every" },
  { kind: "daily", label: "scheduled.kind.daily" },
  { kind: "weekly", label: "scheduled.kind.weekly" },
  { kind: "cron", label: "scheduled.kind.cron" },
];

/** What the form saves: a new schedule's fields, with `folder_id` `null`
 * for no chat folder, so an edit can take a schedule out of its folder. */
export type ScheduleFormValues = Omit<CreateScheduleRequest, "folder_id"> & {
  folder_id: string | null;
};

interface ScheduleFormProps {
  catalog: ModelCatalog;
  /** The chat folders a schedule's runs can be filed in. */
  folders?: ChatFolder[];
  /** The schedule being edited; a new one when left out. */
  initial?: Schedule;
  onSubmit: (body: ScheduleFormValues) => void;
  onCancel: () => void;
  /** True while the schedule is being saved. */
  saving?: boolean;
  /** Why the last save failed. */
  error?: string | null;
}

/** The fields of a rule's form, kept for every kind so switching back and
 * forth loses nothing. */
function ruleFields(rule: ScheduleRule | undefined) {
  const fields = {
    kind: "daily" as RuleKind,
    minutes: 60,
    time: "09:00",
    weekday: 1,
    cron: "",
    original: rule,
  };
  if (!rule) return fields;
  fields.kind = rule.kind;
  if (rule.kind === "every") fields.minutes = Math.max(1, Math.round(rule.seconds / 60));
  if (rule.kind === "daily" || rule.kind === "weekly") {
    fields.time = clockTime(rule.hour, rule.minute);
  }
  if (rule.kind === "weekly") fields.weekday = rule.weekday;
  if (rule.kind === "cron") fields.cron = rule.expression;
  return fields;
}

function buildRule(fields: ReturnType<typeof ruleFields>): ScheduleRule {
  const [hour, minute] = fields.time.split(":").map(Number);
  switch (fields.kind) {
    case "every":
      return { kind: "every", seconds: fields.minutes * 60 };
    case "daily":
      return { kind: "daily", hour, minute };
    case "weekly":
      return { kind: "weekly", weekday: fields.weekday, hour, minute };
    case "cron":
      return { kind: "cron", expression: fields.cron.trim() };
    default:
      // A kind this form does not edit: the rule stays as it was.
      return fields.original as ScheduleRule;
  }
}

/** A schedule's name, prompt, repeat rule, model and chat folder (PRD §6.2
 * Scheduled chats). */
export default function ScheduleForm({
  catalog,
  folders = [],
  initial,
  onSubmit,
  onCancel,
  saving = false,
  error = null,
}: ScheduleFormProps) {
  const id = useId();
  const [name, setName] = useState(initial?.name ?? "");
  const [prompt, setPrompt] = useState(initial?.prompt ?? "");
  const [rule, setRule] = useState(() => ruleFields(initial?.rule));
  const [model, setModel] = useState<SessionModel | null>(
    initial?.model ?? catalog.default ?? null,
  );
  const [folder, setFolder] = useState(initial?.folder_id ?? "");

  const ready =
    name.trim() !== "" &&
    prompt.trim() !== "" &&
    model !== null &&
    (rule.kind !== "cron" || rule.cron.trim() !== "") &&
    (rule.kind === "every" ? rule.minutes >= 1 : true) &&
    (rule.kind !== "daily" && rule.kind !== "weekly" ? true : rule.time !== "");

  function submit(event: FormEvent) {
    event.preventDefault();
    if (!ready || !model) return;
    onSubmit({
      name: name.trim(),
      prompt: prompt.trim(),
      rule: buildRule(rule),
      model,
      folder_id: folder === "" ? null : folder,
    });
  }

  return (
    <form
      aria-label={
        initial
          ? t("scheduled.scheduleForm.edit", { name: initial.name })
          : t("scheduled.scheduleForm.newSchedule")
      }
      className="flex flex-col gap-3 rounded-lg border p-4"
      onSubmit={submit}
    >
      <div className="flex flex-col gap-1 text-sm">
        <label htmlFor={`${id}-name`}>{t("common.name")}</label>
        <Input id={`${id}-name`} value={name} onChange={(e) => setName(e.target.value)} />
      </div>
      <div className="flex flex-col gap-1 text-sm">
        <label htmlFor={`${id}-prompt`}>{t("scheduled.scheduleForm.prompt")}</label>
        <Textarea
          id={`${id}-prompt`}
          rows={4}
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
        />
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1 text-sm">
          {t("scheduled.scheduleForm.repeat")}
          <select
            className={selectClass}
            value={rule.kind}
            onChange={(e) => setRule({ ...rule, kind: e.target.value as RuleKind })}
          >
            {rule.original && !KINDS.some((k) => k.kind === rule.original?.kind) && (
              <option value={rule.original.kind}>{describeRule(rule.original)}</option>
            )}
            {KINDS.map(({ kind, label }) => (
              <option key={kind} value={kind}>
                {t(label)}
              </option>
            ))}
          </select>
        </label>
        {rule.kind === "every" && (
          <div className="flex flex-col gap-1 text-sm">
            <label htmlFor={`${id}-minutes`}>{t("scheduled.scheduleForm.interval")}</label>
            <Input
              id={`${id}-minutes`}
              type="number"
              min={1}
              className="w-24"
              value={rule.minutes}
              onChange={(e) => setRule({ ...rule, minutes: Math.max(0, Number(e.target.value)) })}
            />{" "}
            <span className="text-xs text-muted-foreground">
              {tCount("scheduled.unit.minutes", rule.minutes)}
            </span>
          </div>
        )}
        {rule.kind === "weekly" && (
          <label className="flex flex-col gap-1 text-sm">
            {t("scheduled.scheduleForm.day")}
            <select
              className={selectClass}
              value={rule.weekday}
              onChange={(e) => setRule({ ...rule, weekday: Number(e.target.value) })}
            >
              {weekdays().map((day, i) => (
                <option key={day} value={i}>
                  {day}
                </option>
              ))}
            </select>
          </label>
        )}
        {(rule.kind === "daily" || rule.kind === "weekly") && (
          <div className="flex flex-col gap-1 text-sm">
            <label htmlFor={`${id}-time`}>{t("scheduled.scheduleForm.time")}</label>
            <Input
              id={`${id}-time`}
              type="time"
              className="w-32"
              value={rule.time}
              onChange={(e) => setRule({ ...rule, time: e.target.value })}
            />{" "}
          </div>
        )}
        {rule.kind === "cron" && (
          <div className="flex min-w-60 flex-1 flex-col gap-1 text-sm">
            <label htmlFor={`${id}-cron`}>{t("scheduled.scheduleForm.cronExpression")}</label>
            <Input
              id={`${id}-cron`}
              className="font-mono"
              placeholder="*/30 * * * *"
              value={rule.cron}
              onChange={(e) => setRule({ ...rule, cron: e.target.value })}
            />{" "}
          </div>
        )}
      </div>
      {rule.kind === "cron" && (
        <p className="text-xs text-muted-foreground">
          {t("scheduled.scheduleForm.fiveFieldsMinuteHourDay")}
        </p>
      )}
      <div className="flex items-center gap-2 text-sm">
        <span>{t("common.model")}</span>
        <ModelPicker model={model} catalog={catalog} onChange={setModel} />
      </div>
      {(folders.length > 0 || folder !== "") && (
        <label className="flex flex-col gap-1 text-sm">
          {t("scheduled.scheduleForm.chatFolder")}
          <select
            className={selectClass}
            value={folder}
            onChange={(e) => setFolder(e.target.value)}
          >
            <option value="">{t("scheduled.scheduleForm.noFolder")}</option>
            {folders.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
            {folder !== "" && !folders.some((f) => f.id === folder) && (
              <option value={folder}>{t("scheduled.scheduleForm.aDeletedFolder")}</option>
            )}
          </select>
        </label>
      )}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={saving || !ready}>
          {initial ? t("common.save") : t("scheduled.scheduleForm.createSchedule")}
        </Button>
        <Button type="button" size="sm" variant="outline" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
      </div>
    </form>
  );
}
