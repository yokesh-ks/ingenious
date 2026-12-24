import { Pencil, Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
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
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { relative, t, tn } from "@/i18n";
import type {
  AutomationAction,
  AutomationCondition,
  AutomationField,
  AutomationTrigger,
  WorkAutomation,
  WorkItemPriority,
  WorkItemState,
  WorkTemplate,
} from "@/protocol";
import { PRIORITIES, STATES } from "./api";
import { useAutomationRuns, useAutomations, useTemplates, useUseTemplate } from "./api-more";
import { priorityLabel, stateLabel } from "./labels";

const TRIGGERS: AutomationTrigger[] = ["item_created", "item_updated", "state_changed"];
const FIELDS: AutomationField[] = ["state", "priority", "item_type", "label", "project"];
type ActionType = AutomationAction["kind"];
const ACTIONS: ActionType[] = ["set_state", "set_priority", "add_label", "archive_sessions"];

function triggerLabel(trigger: AutomationTrigger): string {
  switch (trigger) {
    case "item_created":
      return t("work.automations.trigger.itemCreated");
    case "item_updated":
      return t("work.automations.trigger.itemUpdated");
    case "state_changed":
      return t("work.automations.trigger.stateChanged");
  }
}

function fieldLabel(field: AutomationField): string {
  switch (field) {
    case "state":
      return t("work.automations.field.state");
    case "priority":
      return t("work.automations.field.priority");
    case "item_type":
      return t("work.automations.field.itemType");
    case "label":
      return t("work.automations.field.label");
    case "project":
      return t("work.automations.field.project");
  }
}

function actionLabel(type: ActionType): string {
  switch (type) {
    case "set_state":
      return t("work.automations.action.setState");
    case "set_priority":
      return t("work.automations.action.setPriority");
    case "add_label":
      return t("work.automations.action.addLabel");
    case "archive_sessions":
      return t("work.automations.action.archiveSessions");
  }
}

function says(action: AutomationAction): string {
  switch (action.kind) {
    case "set_state":
      return t("work.automations.says.setState", { state: stateLabel(action.state) });
    case "set_priority":
      return t("work.automations.says.setPriority", { priority: priorityLabel(action.priority) });
    case "add_label":
      return t("work.automations.says.addLabel", { label: action.label });
    case "archive_sessions":
      return t("work.automations.says.archiveSessions");
  }
}

/** A rule in one sentence: "When an item is made, if state is todo: set the priority to high". */
export function summary(rule: Pick<WorkAutomation, "trigger" | "conditions" | "actions">): string {
  const when = triggerLabel(rule.trigger);
  const then = rule.actions.map(says).join(", ");
  // oxlint-disable-next-line unicorn/no-thenable -- the catalogue's placeholder is named {then}
  if (rule.conditions.length === 0) return t("work.automations.summary", { when, then });
  const conditions = rule.conditions
    .map((c) =>
      t("work.automations.says.condition", { field: fieldLabel(c.field), value: c.value }),
    )
    .join(", ");
  // oxlint-disable-next-line unicorn/no-thenable -- the catalogue's placeholder is named {then}
  return t("work.automations.summaryIf", { when, if: conditions, then });
}

function blankAction(type: ActionType): AutomationAction {
  switch (type) {
    case "set_state":
      return { kind: type, state: "in_progress" };
    case "set_priority":
      return { kind: type, priority: "high" };
    case "add_label":
      return { kind: type, label: "" };
    case "archive_sessions":
      return { kind: type };
  }
}

type Keyed<T> = T & { key: string };
type Draft = {
  name: string;
  enabled: boolean;
  trigger: AutomationTrigger;
  conditions: Array<Keyed<AutomationCondition>>;
  actions: Array<Keyed<AutomationAction>>;
};

let nextKey = 0;
const keyed = <T extends object>(value: T): Keyed<T> => ({ ...value, key: String(nextKey++) });
const unkeyed = <T extends object>({ key: _key, ...value }: Keyed<T>) => value as unknown as T;

function RuleForm({ editing, onDone }: { editing: WorkAutomation | null; onDone: () => void }) {
  const rules = useAutomations();
  const [draft, setDraft] = useState<Draft>(
    editing
      ? {
          name: editing.name,
          enabled: editing.enabled,
          trigger: editing.trigger,
          conditions: editing.conditions.map(keyed),
          actions: editing.actions.map(keyed),
        }
      : {
          name: "",
          enabled: true,
          trigger: "item_created",
          conditions: [],
          actions: [keyed(blankAction("set_priority"))],
        },
  );
  const patch = (next: Partial<Draft>) => setDraft((d) => ({ ...d, ...next }));
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!draft.name.trim() || draft.actions.length === 0) return;
    const body = {
      ...draft,
      name: draft.name.trim(),
      conditions: draft.conditions.map(unkeyed<AutomationCondition>),
      actions: draft.actions.map(unkeyed<AutomationAction>),
    };
    const done = { onSuccess: onDone };
    if (editing) rules.save.mutate({ id: editing.id, body }, done);
    else rules.create.mutate(body, done);
  };
  return (
    <form
      onSubmit={submit}
      aria-label={editing ? t("work.automations.editRule") : t("work.automations.newRule")}
      className="flex max-w-2xl flex-col gap-3 rounded-lg border border-line p-4"
    >
      <div className="flex items-end gap-2">
        <div className="flex flex-1 flex-col gap-1.5">
          <Label htmlFor="rule-name" className="text-xs text-ink-muted">
            {t("work.automations.name")}
          </Label>
          <Input
            id="rule-name"
            value={draft.name}
            onChange={(e) => patch({ name: e.target.value })}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="rule-trigger" className="text-xs text-ink-muted">
            {t("work.automations.when")}
          </Label>
          <Select
            value={draft.trigger}
            onValueChange={(v) => patch({ trigger: v as AutomationTrigger })}
          >
            <SelectTrigger id="rule-trigger" className="w-72">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {TRIGGERS.map((tr) => (
                <SelectItem key={tr} value={tr}>
                  {triggerLabel(tr)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="text-xs text-ink-muted">{t("work.automations.onlyIf")}</legend>
        {draft.conditions.map((c, i) => (
          <div key={c.key} className="flex gap-2">
            <Select
              value={c.field}
              onValueChange={(v) =>
                patch({
                  conditions: draft.conditions.map((x, j) =>
                    j === i ? { ...x, field: v as AutomationField } : x,
                  ),
                })
              }
            >
              <SelectTrigger
                size="sm"
                aria-label={t("work.automations.field.state")}
                className="w-36"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {FIELDS.map((f) => (
                  <SelectItem key={f} value={f}>
                    {fieldLabel(f)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Input
              aria-label={t("work.automations.value")}
              placeholder={t("work.automations.value")}
              value={c.value}
              onChange={(e) =>
                patch({
                  conditions: draft.conditions.map((x, j) =>
                    j === i ? { ...x, value: e.target.value } : x,
                  ),
                })
              }
              className="h-8"
            />
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("work.automations.removeCondition")}
              onClick={() => patch({ conditions: draft.conditions.filter((_, j) => j !== i) })}
            >
              <X />
            </Button>
          </div>
        ))}
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className="self-start"
          onClick={() =>
            patch({
              conditions: [
                ...draft.conditions,
                keyed<AutomationCondition>({ field: "state", value: "" }),
              ],
            })
          }
        >
          {t("work.automations.addCondition")}
        </Button>
      </fieldset>
      <fieldset className="flex flex-col gap-2">
        <legend className="text-xs text-ink-muted">{t("work.automations.then")}</legend>
        {draft.actions.map((a, i) => (
          <div key={a.key} className="flex gap-2">
            <Select
              value={a.kind}
              onValueChange={(v) =>
                patch({
                  actions: draft.actions.map((x, j) =>
                    j === i ? { ...blankAction(v as ActionType), key: x.key } : x,
                  ),
                })
              }
            >
              <SelectTrigger size="sm" aria-label={t("work.automations.then")} className="w-44">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {ACTIONS.map((type) => (
                  <SelectItem key={type} value={type}>
                    {actionLabel(type)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {a.kind === "set_state" && (
              <Select
                value={a.state}
                onValueChange={(v) =>
                  patch({
                    actions: draft.actions.map((x, j) =>
                      j === i ? { kind: "set_state", state: v as WorkItemState, key: x.key } : x,
                    ),
                  })
                }
              >
                <SelectTrigger size="sm" aria-label={t("work.automations.value")} className="w-36">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {STATES.map((s) => (
                    <SelectItem key={s} value={s}>
                      {stateLabel(s)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
            {a.kind === "set_priority" && (
              <Select
                value={a.priority}
                onValueChange={(v) =>
                  patch({
                    actions: draft.actions.map((x, j) =>
                      j === i
                        ? { kind: "set_priority", priority: v as WorkItemPriority, key: x.key }
                        : x,
                    ),
                  })
                }
              >
                <SelectTrigger size="sm" aria-label={t("work.automations.value")} className="w-36">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {PRIORITIES.map((p) => (
                    <SelectItem key={p} value={p}>
                      {priorityLabel(p)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
            {a.kind === "add_label" && (
              <Input
                aria-label={t("work.automations.value")}
                value={a.label}
                onChange={(e) =>
                  patch({
                    actions: draft.actions.map((x, j) =>
                      j === i ? { kind: "add_label", label: e.target.value, key: x.key } : x,
                    ),
                  })
                }
                className="h-8 w-44"
              />
            )}
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("work.automations.removeAction")}
              onClick={() => patch({ actions: draft.actions.filter((_, j) => j !== i) })}
            >
              <X />
            </Button>
          </div>
        ))}
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className="self-start"
          onClick={() => patch({ actions: [...draft.actions, keyed(blankAction("add_label"))] })}
        >
          {t("work.automations.addAction")}
        </Button>
      </fieldset>
      <p className="text-xs text-ink-muted">{summary(draft)}</p>
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={!draft.name.trim() || draft.actions.length === 0}>
          {t("work.automations.saveRule")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.automations.cancel")}
        </Button>
      </div>
    </form>
  );
}

function TemplateForm({ editing, onDone }: { editing: WorkTemplate | null; onDone: () => void }) {
  const templates = useTemplates();
  const [form, setForm] = useState({
    name: editing?.name ?? "",
    title: editing?.title ?? "",
    description: editing?.description ?? "",
    priority: editing?.priority ?? ("none" as WorkItemPriority),
    labels: editing?.labels.join(", ") ?? "",
  });
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!form.name.trim()) return;
    const body = {
      name: form.name.trim(),
      title: form.title,
      description: form.description,
      priority: form.priority,
      labels: form.labels
        .split(",")
        .map((l) => l.trim())
        .filter(Boolean),
      item_type: editing?.item_type ?? "task",
    };
    if (editing) templates.save.mutate({ id: editing.id, body }, { onSuccess: onDone });
    else templates.create.mutate(body, { onSuccess: onDone });
  };
  return (
    <form
      onSubmit={submit}
      aria-label={editing ? t("work.automations.editTemplate") : t("work.automations.newTemplate")}
      className="grid max-w-2xl gap-3 rounded-lg border border-line p-4 sm:grid-cols-2"
    >
      <Input
        aria-label={t("work.automations.name")}
        placeholder={t("work.automations.name")}
        value={form.name}
        onChange={(e) => setForm({ ...form, name: e.target.value })}
      />
      <Input
        aria-label={t("work.automations.itemTitle")}
        placeholder={t("work.automations.itemTitle")}
        value={form.title}
        onChange={(e) => setForm({ ...form, title: e.target.value })}
      />
      <Textarea
        aria-label={t("work.automations.description")}
        placeholder={t("work.automations.description")}
        value={form.description}
        onChange={(e) => setForm({ ...form, description: e.target.value })}
        className="sm:col-span-2"
      />
      <Select
        value={form.priority}
        onValueChange={(v) => setForm({ ...form, priority: v as WorkItemPriority })}
      >
        <SelectTrigger aria-label={t("work.field.priority")}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {PRIORITIES.map((p) => (
            <SelectItem key={p} value={p}>
              {priorityLabel(p)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Input
        aria-label={t("work.automations.labels")}
        placeholder={t("work.automations.labels")}
        value={form.labels}
        onChange={(e) => setForm({ ...form, labels: e.target.value })}
      />
      <div className="flex gap-2 sm:col-span-2">
        <Button type="submit" size="sm" disabled={!form.name.trim()}>
          {t("work.automations.saveTemplate")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.automations.cancel")}
        </Button>
      </div>
    </form>
  );
}

/** Rules that change work items for you, the runs they made, and templates for new items. */
export function AutomationsPage() {
  const rules = useAutomations();
  const runs = useAutomationRuns();
  const templates = useTemplates();
  const use = useUseTemplate();
  const [rule, setRule] = useState<WorkAutomation | "new" | null>(null);
  const [template, setTemplate] = useState<WorkTemplate | "new" | null>(null);
  const [made, setMade] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-8 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.automations.intro")}</p>
      <section aria-label={t("work.automations.rules")} className="flex flex-col gap-3">
        <div className="flex items-center gap-2">
          <h2 className="flex-1 text-lg font-medium">{t("work.automations.rules")}</h2>
          <Button size="sm" variant="outline" className="gap-1.5" onClick={() => setRule("new")}>
            <Plus aria-hidden />
            {t("work.automations.newRule")}
          </Button>
        </div>
        {rule && (
          <RuleForm
            key={rule === "new" ? "new" : rule.id}
            editing={rule === "new" ? null : rule}
            onDone={() => setRule(null)}
          />
        )}
        {(rules.list.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">
            {rules.list.isPending ? t("work.automations.reading") : t("work.automations.noRules")}
          </p>
        ) : (
          <ul className="flex max-w-3xl flex-col gap-2">
            {(rules.list.data ?? []).map((r) => (
              <li
                key={r.id}
                className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
              >
                <Switch
                  checked={r.enabled}
                  aria-label={`${t("work.automations.on")} ${r.name}`}
                  onCheckedChange={(enabled) =>
                    rules.save.mutate({
                      id: r.id,
                      body: {
                        name: r.name,
                        enabled,
                        trigger: r.trigger,
                        conditions: r.conditions,
                        actions: r.actions,
                      },
                    })
                  }
                />
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="text-sm font-medium">{r.name}</span>
                  <span className="truncate text-xs text-ink-muted">{summary(r)}</span>
                </span>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t("work.automations.edit", { name: r.name })}
                  onClick={() => setRule(r)}
                >
                  <Pencil />
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t("work.automations.delete", { name: r.name })}
                  onClick={() => rules.remove.mutate(r.id)}
                >
                  <Trash2 />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section aria-label={t("work.automations.runs")} className="flex flex-col gap-2">
        <h2 className="text-lg font-medium">{t("work.automations.runs")}</h2>
        {(runs.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">{t("work.automations.noRuns")}</p>
        ) : (
          <ul className="flex max-w-3xl flex-col gap-1 text-sm">
            {(runs.data ?? []).map((run) => (
              <li key={run.id} className="flex gap-3">
                <span className="w-28 text-ink-muted">{relative(Number(run.at))}</span>
                <span className="flex-1">{run.automation_name}</span>
                {run.archived_sessions > 0 && (
                  <span className="text-ink-muted">
                    {tn("work.automations.archived", run.archived_sessions)}
                  </span>
                )}
                {run.error && <span className="text-fault">{run.error}</span>}
              </li>
            ))}
          </ul>
        )}
      </section>
      <section aria-label={t("work.automations.templates")} className="flex flex-col gap-3">
        <div className="flex items-center gap-2">
          <h2 className="flex-1 text-lg font-medium">{t("work.automations.templates")}</h2>
          <Button
            size="sm"
            variant="outline"
            className="gap-1.5"
            onClick={() => setTemplate("new")}
          >
            <Plus aria-hidden />
            {t("work.automations.newTemplate")}
          </Button>
        </div>
        {template && (
          <TemplateForm
            key={template === "new" ? "new" : template.id}
            editing={template === "new" ? null : template}
            onDone={() => setTemplate(null)}
          />
        )}
        {made && (
          <p role="status" className="text-sm text-done">
            {made}
          </p>
        )}
        {(templates.list.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">{t("work.automations.noTemplates")}</p>
        ) : (
          <ul className="flex max-w-3xl flex-col gap-2">
            {(templates.list.data ?? []).map((tp) => (
              <li
                key={tp.id}
                className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="text-sm font-medium">{tp.name}</span>
                  <span className="truncate text-xs text-ink-muted">{tp.title}</span>
                </span>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    use.mutate(
                      { id: tp.id, title: null },
                      {
                        onSuccess: (item) =>
                          setMade(t("work.automations.made", { number: String(item.number) })),
                      },
                    )
                  }
                >
                  {t("work.automations.newItem")}
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t("work.automations.edit", { name: tp.name })}
                  onClick={() => setTemplate(tp)}
                >
                  <Pencil />
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t("work.automations.delete", { name: tp.name })}
                  onClick={() => templates.remove.mutate(tp.id)}
                >
                  <Trash2 />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
