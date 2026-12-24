import { Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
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
import type { WorkItemType, WorkPropertyKind } from "@/protocol";
import { useItemTypes } from "./api-more";

const KINDS: WorkPropertyKind[] = ["text", "number", "date", "select", "checkbox"];
const kindLabel = (kind: WorkPropertyKind) => {
  switch (kind) {
    case "text":
      return t("work.kind.text");
    case "number":
      return t("work.kind.number");
    case "date":
      return t("work.kind.date");
    case "select":
      return t("work.kind.select");
    case "checkbox":
      return t("work.kind.checkbox");
  }
};

function TypeCard({ type }: { type: WorkItemType }) {
  const types = useItemTypes();
  const [name, setName] = useState("");
  const [kind, setKind] = useState<WorkPropertyKind>("text");
  const [options, setOptions] = useState("");
  const add = (event: React.FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    const list =
      kind === "select"
        ? options
            .split(",")
            .map((o) => o.trim())
            .filter(Boolean)
        : [];
    types.addProperty.mutate(
      { type: type.key, name: name.trim(), kind, options: list },
      {
        onSuccess: () => {
          setName("");
          setOptions("");
        },
      },
    );
  };
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex items-center gap-2">
        <h3 className="flex-1 font-medium">{type.name}</h3>
        {type.built_in ? (
          <Badge variant="secondary">{t("work.types.builtIn")}</Badge>
        ) : (
          <Button
            size="sm"
            variant="ghost"
            className="gap-1.5 text-fault"
            onClick={() =>
              window.confirm(t("work.types.confirmDelete", { name: type.name })) &&
              types.remove.mutate(type.key)
            }
          >
            <Trash2 aria-hidden />
            {t("work.types.delete")}
          </Button>
        )}
      </div>
      {type.properties.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("work.types.noProperties")}</p>
      ) : (
        <ul aria-label={type.name} className="flex flex-col gap-1 text-sm">
          {type.properties.map((p) => (
            <li key={p.id} className="flex items-center gap-2">
              <span className="flex-1">{p.name}</span>
              <span className="text-xs text-ink-muted">{kindLabel(p.kind)}</span>
              {p.options.length > 0 && (
                <span className="text-xs text-ink-faint">{p.options.join(", ")}</span>
              )}
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t("work.types.property.remove", { name: p.name })}
                onClick={() => types.removeProperty.mutate(p.id)}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={add} className="flex flex-wrap gap-2">
        <Input
          aria-label={t("work.types.property.name")}
          placeholder={t("work.types.property.name")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="h-8 w-44"
        />
        <Select value={kind} onValueChange={(v) => setKind(v as WorkPropertyKind)}>
          <SelectTrigger size="sm" aria-label={t("work.types.property.kind")} className="w-32">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {kindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {kind === "select" && (
          <Input
            aria-label={t("work.types.property.options")}
            placeholder={t("work.types.property.optionsHint")}
            value={options}
            onChange={(e) => setOptions(e.target.value)}
            className="h-8 w-56"
          />
        )}
        <Button size="sm" variant="outline" type="submit" disabled={!name.trim()}>
          {t("work.types.property.add")}
        </Button>
      </form>
    </li>
  );
}

/** Kinds of work item, each with its own fields. */
export function TypesPage() {
  const types = useItemTypes();
  const [name, setName] = useState("");
  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.types.intro")}</p>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim()) types.create.mutate(name.trim(), { onSuccess: () => setName("") });
        }}
      >
        <Input
          aria-label={t("work.types.typeName")}
          placeholder={t("work.types.newType")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="h-8 w-56"
        />
        <Button size="sm" type="submit" className="gap-1.5" disabled={!name.trim()}>
          <Plus aria-hidden />
          {t("work.types.add")}
        </Button>
      </form>
      {types.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("work.types.reading")}
        </p>
      ) : (
        <ul className="grid gap-3 xl:grid-cols-2">
          {(types.list.data ?? []).map((type) => (
            <TypeCard key={type.key} type={type} />
          ))}
        </ul>
      )}
    </div>
  );
}
