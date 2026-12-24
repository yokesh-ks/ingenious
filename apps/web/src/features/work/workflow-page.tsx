import { ArrowDown, ArrowUp, Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { t } from "@/i18n";
import type { WorkStateGroup } from "@/protocol";
import { GROUPS, useRepositories, useWorkflow } from "./api";
import { groupLabel } from "./labels";

function GroupSelect({
  value,
  label,
  onChange,
}: {
  value: WorkStateGroup;
  label: string;
  onChange: (group: WorkStateGroup) => void;
}) {
  return (
    <Select value={value} onValueChange={(v) => onChange(v as WorkStateGroup)}>
      <SelectTrigger size="sm" aria-label={label} className="w-36">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {GROUPS.map((g) => (
          <SelectItem key={g} value={g}>
            {groupLabel(g)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Workflow({ project }: { project: string }) {
  const flow = useWorkflow(project);
  const [name, setName] = useState("");
  const [group, setGroup] = useState<WorkStateGroup>("unstarted");
  const states = flow.states.data ?? [];
  const move = (index: number, by: -1 | 1) => {
    const ids = states.map((s) => s.id);
    const other = index + by;
    if (other < 0 || other >= ids.length) return;
    [ids[index], ids[other]] = [ids[other] as string, ids[index] as string];
    flow.reorder.mutate(ids);
  };
  if (flow.states.isPending) {
    return (
      <p role="status" className="text-sm text-ink-muted">
        {t("work.workflow.reading")}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <ol aria-label={t("work.workflow.label")} className="flex flex-col gap-2">
        {states.map((state, index) => (
          <li key={state.id} className="flex items-center gap-2">
            <Input
              aria-label={t("work.workflow.nameOf", { name: state.name })}
              defaultValue={state.name}
              onBlur={(e) =>
                e.target.value.trim() &&
                e.target.value !== state.name &&
                flow.rename.mutate({ id: state.id, name: e.target.value.trim() })
              }
              className="h-8 w-56"
            />
            <GroupSelect
              value={state.group}
              label={t("work.workflow.groupOf", { name: state.name })}
              onChange={(next) => flow.rename.mutate({ id: state.id, group: next })}
            />
            <Button
              size="icon-sm"
              variant="ghost"
              disabled={index === 0}
              aria-label={t("work.workflow.moveUp", { name: state.name })}
              onClick={() => move(index, -1)}
            >
              <ArrowUp />
            </Button>
            <Button
              size="icon-sm"
              variant="ghost"
              disabled={index === states.length - 1}
              aria-label={t("work.workflow.moveDown", { name: state.name })}
              onClick={() => move(index, 1)}
            >
              <ArrowDown />
            </Button>
          </li>
        ))}
      </ol>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim()) return;
          flow.add.mutate({ name: name.trim(), group }, { onSuccess: () => setName("") });
        }}
      >
        <Input
          aria-label={t("work.workflow.newState")}
          placeholder={t("work.workflow.newState")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="h-8 w-56"
        />
        <GroupSelect value={group} label={t("work.workflow.newGroup")} onChange={setGroup} />
        <Button size="sm" type="submit" className="gap-1.5" disabled={!name.trim()}>
          <Plus aria-hidden />
          {t("work.workflow.add")}
        </Button>
      </form>
    </div>
  );
}

/** Each repository's workflow: its states in order, each in one of five groups. */
export function WorkflowPage() {
  const repositories = useRepositories();
  const [picked, setPicked] = useState<string | null>(null);
  const list = repositories.data ?? [];
  const project = picked ?? list[0]?.id ?? null;
  return (
    <div className="flex flex-col gap-4 p-4">
      <Select value={project ?? undefined} onValueChange={setPicked}>
        <SelectTrigger aria-label={t("work.field.project")} className="w-72">
          <SelectValue placeholder={t("work.panel.noRepository")} />
        </SelectTrigger>
        <SelectContent>
          {list.map((p) => (
            <SelectItem key={p.id} value={p.id}>
              {p.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {project ? (
        <Workflow key={project} project={project} />
      ) : (
        <p className="text-sm text-ink-muted">{t("work.panel.noRepository")}</p>
      )}
    </div>
  );
}
