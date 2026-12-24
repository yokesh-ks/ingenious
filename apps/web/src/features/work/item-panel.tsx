import { Archive, Trash2, X } from "lucide-react";
import { useState } from "react";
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
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import { number, t } from "@/i18n";
import type { WorkItem, WorkItemPriority, WorkItemState, WorkRelationKind } from "@/protocol";
import { PRIORITIES, STATES, useItemActions, useRelations } from "./api";
import { ItemCustomers, ItemSessions, ItemTime } from "./item-extras";
import { numberLabel, parseNumber, priorityLabel, relationLabel, stateLabel } from "./labels";

const KINDS: WorkRelationKind[] = [
  "blocks",
  "blocked_by",
  "relates_to",
  "duplicates",
  "duplicated_by",
];

function Field({ id, label, children }: { id: string; label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id} className="text-xs text-ink-muted">
        {label}
      </Label>
      {children}
    </div>
  );
}

function Relations({ item }: { item: WorkItem }) {
  const { relations, add, remove, setParent } = useRelations(item.id);
  const [kind, setKind] = useState<WorkRelationKind>("relates_to");
  const [other, setOther] = useState("");
  const [parent, setParentText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const data = relations.data;
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    const n = parseNumber(other);
    if (n === null) return setError(t("work.relation.numberInvalid"));
    setError(null);
    add.mutate({ kind, number: n }, { onSuccess: () => setOther("") });
  };
  const submitParent = (event: React.FormEvent) => {
    event.preventDefault();
    const n = parseNumber(parent);
    if (n === null) return setError(t("work.relation.numberInvalid"));
    setError(null);
    setParent.mutate(n, { onSuccess: () => setParentText("") });
  };
  return (
    <section
      aria-label={t("work.relation.relations")}
      className="flex flex-col gap-3 border-t border-line pt-4"
    >
      <h3 className="text-sm font-medium">{t("work.relation.parent")}</h3>
      {data?.parent ? (
        <div className="flex items-center gap-2 text-sm">
          <span className="text-ink-muted">{numberLabel(data.parent.number)}</span>
          <span className="flex-1 truncate">{data.parent.title}</span>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={t("work.relation.removeParent")}
            onClick={() => setParent.mutate(null)}
          >
            <X />
          </Button>
        </div>
      ) : (
        <form onSubmit={submitParent} className="flex gap-2">
          <Input
            aria-label={t("work.relation.parentNumber")}
            placeholder={t("work.relation.parentNumber")}
            value={parent}
            onChange={(e) => setParentText(e.target.value)}
            className="h-8"
          />
          <Button size="sm" variant="outline" type="submit">
            {t("work.relation.setParent")}
          </Button>
        </form>
      )}
      <h3 className="text-sm font-medium">{t("work.relation.subItems")}</h3>
      {data && data.children.length > 0 ? (
        <>
          <p className="text-xs text-ink-muted">
            {t("work.relation.progress", {
              done: number(data.children_done),
              total: number(data.children.length),
            })}
          </p>
          <ul className="flex flex-col gap-1 text-sm">
            {data.children.map((child) => (
              <li key={child.id} className="flex gap-2">
                <span className="text-ink-muted">{numberLabel(child.number)}</span>
                <span className="flex-1 truncate">{child.title}</span>
                <span className="text-xs text-ink-faint">{stateLabel(child.state)}</span>
              </li>
            ))}
          </ul>
        </>
      ) : (
        <p className="text-sm text-ink-muted">{t("work.relation.noSubItems")}</p>
      )}
      <h3 className="text-sm font-medium">{t("work.relation.relations")}</h3>
      {data && data.relations.length > 0 ? (
        <ul className="flex flex-col gap-1 text-sm">
          {data.relations.map((relation) => (
            <li key={`${relation.kind}:${relation.item.id}`} className="flex items-center gap-2">
              <span className="w-24 shrink-0 text-xs text-ink-muted">
                {relationLabel(relation.kind)}
              </span>
              <span className="text-ink-muted">{numberLabel(relation.item.number)}</span>
              <span className="flex-1 truncate">{relation.item.title}</span>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t("work.relation.remove", { number: String(relation.item.number) })}
                onClick={() => remove.mutate({ kind: relation.kind, other: relation.item.id })}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-ink-muted">{t("work.relation.noRelations")}</p>
      )}
      <form onSubmit={submit} className="flex gap-2">
        <Select value={kind} onValueChange={(v) => setKind(v as WorkRelationKind)}>
          <SelectTrigger size="sm" aria-label={t("work.relation.kind")} className="w-36">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {relationLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Input
          aria-label={t("work.relation.otherNumber")}
          placeholder={t("work.relation.otherNumber")}
          value={other}
          onChange={(e) => setOther(e.target.value)}
          className="h-8"
        />
        <Button size="sm" variant="outline" type="submit">
          {t("work.relation.add")}
        </Button>
      </form>
      {error && (
        <p role="alert" className="text-sm text-fault">
          {error}
        </p>
      )}
    </section>
  );
}

/** A work item's fields, relations and actions, in a side panel. */
export function ItemPanel({ item, onClose }: { item: WorkItem | null; onClose: () => void }) {
  const actions = useItemActions();
  return (
    <Sheet open={item !== null} onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-lg">
        {item && <ItemFields key={item.id} item={item} onClose={onClose} actions={actions} />}
      </SheetContent>
    </Sheet>
  );
}

function ItemFields({
  item,
  onClose,
  actions,
}: {
  item: WorkItem;
  onClose: () => void;
  actions: ReturnType<typeof useItemActions>;
}) {
  const save = (patch: Partial<WorkItem>) => actions.update.mutate({ id: item.id, patch });
  const [estimateError, setEstimateError] = useState(false);
  return (
    <>
      <SheetHeader>
        <SheetTitle>{numberLabel(item.number)}</SheetTitle>
        <SheetDescription>{t("work.panel.label")}</SheetDescription>
      </SheetHeader>
      <div className="flex flex-col gap-4 px-4 pb-6">
        <Field id="work-title" label={t("work.field.title")}>
          <Input
            id="work-title"
            defaultValue={item.title}
            onBlur={(e) =>
              e.target.value.trim() &&
              e.target.value !== item.title &&
              save({ title: e.target.value.trim() })
            }
          />
        </Field>
        <Field id="work-description" label={t("work.field.description")}>
          <Textarea
            id="work-description"
            rows={5}
            defaultValue={item.description}
            onBlur={(e) =>
              e.target.value !== item.description && save({ description: e.target.value })
            }
          />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field id="work-state" label={t("work.field.state")}>
            <Select value={item.state} onValueChange={(v) => save({ state: v as WorkItemState })}>
              <SelectTrigger id="work-state" className="w-full">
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
          </Field>
          <Field id="work-priority" label={t("work.field.priority")}>
            <Select
              value={item.priority}
              onValueChange={(v) => save({ priority: v as WorkItemPriority })}
            >
              <SelectTrigger id="work-priority" className="w-full">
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
          </Field>
          <Field id="work-due" label={t("work.field.dueDate")}>
            <Input
              id="work-due"
              type="date"
              defaultValue={item.due_date ?? ""}
              onBlur={(e) =>
                (e.target.value || null) !== item.due_date &&
                save({ due_date: e.target.value || null })
              }
            />
          </Field>
          <Field id="work-estimate" label={t("work.field.estimate")}>
            <Input
              id="work-estimate"
              inputMode="decimal"
              defaultValue={item.estimate ?? ""}
              aria-invalid={estimateError || undefined}
              onBlur={(e) => {
                const text = e.target.value.trim();
                const value = text === "" ? null : Number(text);
                const bad = value !== null && Number.isNaN(value);
                setEstimateError(bad);
                if (!bad && value !== item.estimate) save({ estimate: value });
              }}
            />
          </Field>
        </div>
        {estimateError && (
          <p role="alert" className="text-sm text-fault">
            {t("work.panel.estimateInvalid")}
          </p>
        )}
        <Field id="work-labels" label={t("work.field.labels")}>
          <Input
            id="work-labels"
            defaultValue={item.labels.join(", ")}
            aria-describedby="work-labels-hint"
            onBlur={(e) => {
              const labels = e.target.value
                .split(",")
                .map((l) => l.trim())
                .filter(Boolean);
              if (labels.join(",") !== item.labels.join(",")) save({ labels });
            }}
          />
          <span id="work-labels-hint" className="text-xs text-ink-faint">
            {t("work.panel.labelsHint")}
          </span>
        </Field>
        <Relations item={item} />
        <ItemSessions item={item} />
        <ItemTime item={item} />
        <ItemCustomers item={item} />
        <div className="flex gap-2 border-t border-line pt-4">
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => actions.archive.mutate(item.id, { onSuccess: onClose })}
          >
            <Archive aria-hidden />
            {t("work.panel.archive")}
          </Button>
          <AlertDialog>
            <AlertDialogTrigger asChild>
              <Button variant="outline" size="sm" className="gap-1.5 text-fault">
                <Trash2 aria-hidden />
                {t("work.panel.delete")}
              </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>{t("work.panel.delete")}</AlertDialogTitle>
                <AlertDialogDescription>
                  {t("work.panel.confirmDelete", { number: String(item.number) })}
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>{t("work.panel.cancel")}</AlertDialogCancel>
                <AlertDialogAction
                  onClick={() => actions.trash.mutate(item.id, { onSuccess: onClose })}
                >
                  {t("work.panel.delete")}
                </AlertDialogAction>
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        </div>
      </div>
    </>
  );
}
