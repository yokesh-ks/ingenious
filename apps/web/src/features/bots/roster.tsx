import { Link } from "@tanstack/react-router";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { ApprovalMode, Bot, SessionModel } from "@/protocol";
import { useModelCatalog } from "../session/composer/api";
import { useBots, useComputers, useEngines } from "./api";
import { botStateLabel, botStateTone } from "./labels";

const MODES: ApprovalMode[] = ["ask", "auto_edit", "full_auto"];
const DEFAULT = "__default__";

function modeLabel(mode: ApprovalMode): string {
  switch (mode) {
    case "ask":
      return t("lib.approvalMode.ask");
    case "auto_edit":
      return t("lib.approvalMode.autoEdit");
    case "full_auto":
      return t("lib.approvalMode.fullAuto");
  }
}

type Form = {
  name: string;
  persona: string;
  model: string;
  folder: string;
  approval_mode: ApprovalMode;
  engine: string;
  apps: string;
  computer: string;
  image: string;
  hostOk: boolean;
};

const modelKey = (m: SessionModel | null) => (m ? `${m.provider}/${m.model}` : DEFAULT);

function BotForm({ editing, onDone }: { editing: Bot | null; onDone: () => void }) {
  const bots = useBots();
  const catalog = useModelCatalog();
  const engines = useEngines();
  const computers = useComputers();
  const [form, setForm] = useState<Form>({
    name: editing?.name ?? "",
    persona: editing?.persona ?? "",
    model: modelKey(editing?.model ?? null),
    folder: editing?.folder ?? "",
    approval_mode: editing?.approval_mode ?? "ask",
    engine: editing?.engine ?? "ingenious",
    apps: editing?.connected_apps.join(", ") ?? "",
    computer: editing?.computer ?? "container",
    image: editing?.computer_image ?? "",
    hostOk: editing?.computer === "host",
  });
  const set = (patch: Partial<Form>) => setForm((f) => ({ ...f, ...patch }));
  const models = (catalog.data?.providers ?? []).flatMap((p) =>
    p.models.map((m) => ({
      key: `${p.id}/${m.id}`,
      label: `${p.name} · ${m.name}`,
      provider: p.id,
      model: m.id,
    })),
  );
  const docker = computers.data?.docker_available ?? true;
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!form.name.trim()) return;
    if (form.computer === "host" && !form.hostOk) return;
    const picked = models.find((m) => m.key === form.model);
    const body = {
      name: form.name.trim(),
      persona: form.persona,
      model: picked ? { provider: picked.provider, model: picked.model, effort: "medium" } : null,
      folder: form.folder.trim() || null,
      approval_mode: form.approval_mode,
      engine: form.engine || null,
      connected_apps: form.apps
        .split(",")
        .map((a) => a.trim())
        .filter(Boolean),
      computer: form.computer,
      computer_image: form.computer === "container" && form.image.trim() ? form.image.trim() : null,
      host_ok: form.computer === "host" && form.hostOk,
    };
    if (editing) bots.save.mutate({ id: editing.id, body }, { onSuccess: onDone });
    else bots.create.mutate(body, { onSuccess: onDone });
  };
  return (
    <form
      onSubmit={submit}
      aria-label={editing ? t("bots.edit") : t("bots.new")}
      className="grid max-w-3xl gap-3 rounded-lg border border-line p-4 sm:grid-cols-2"
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-name">{t("bots.name")}</Label>
        <Input id="bot-name" value={form.name} onChange={(e) => set({ name: e.target.value })} />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-model">{t("bots.defaultModel")}</Label>
        {models.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("bots.noModels")}</p>
        ) : (
          <Select value={form.model} onValueChange={(v) => set({ model: v })}>
            <SelectTrigger id="bot-model" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={DEFAULT}>{t("bots.defaultModel")}</SelectItem>
              {models.map((m) => (
                <SelectItem key={m.key} value={m.key}>
                  {m.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
      </div>
      <div className="flex flex-col gap-1.5 sm:col-span-2">
        <Label htmlFor="bot-persona">{t("bots.persona")}</Label>
        <Textarea
          id="bot-persona"
          rows={3}
          placeholder={t("bots.personaHint")}
          value={form.persona}
          onChange={(e) => set({ persona: e.target.value })}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-folder">{t("bots.folder")}</Label>
        <Input
          id="bot-folder"
          placeholder={t("bots.folderHint")}
          value={form.folder}
          onChange={(e) => set({ folder: e.target.value })}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-mode">{t("stats.event.approvalMode")}</Label>
        <Select
          value={form.approval_mode}
          onValueChange={(v) => set({ approval_mode: v as ApprovalMode })}
        >
          <SelectTrigger id="bot-mode" className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {MODES.map((m) => (
              <SelectItem key={m} value={m}>
                {modeLabel(m)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-engine">{t("bots.engine")}</Label>
        <Select value={form.engine} onValueChange={(v) => set({ engine: v })}>
          <SelectTrigger id="bot-engine" className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(engines.data ?? [{ id: "ingenious", name: "Ingenious", available: true }]).map(
              (e) => (
                <SelectItem key={e.id} value={e.id}>
                  {e.available ? e.name : t("bots.engineMissing", { name: e.name })}
                </SelectItem>
              ),
            )}
          </SelectContent>
        </Select>
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="bot-apps">{t("bots.apps")}</Label>
        <Input
          id="bot-apps"
          placeholder={t("bots.appsHint")}
          value={form.apps}
          onChange={(e) => set({ apps: e.target.value })}
        />
      </div>
      <fieldset className="flex flex-col gap-2 sm:col-span-2">
        <legend className="mb-1 text-sm font-medium">{t("bots.computer.label")}</legend>
        <RadioGroup
          value={form.computer}
          onValueChange={(v) => set({ computer: v })}
          className="gap-2"
        >
          <div className="flex items-start gap-2">
            <RadioGroupItem id="bot-container" value="container" />
            <Label
              htmlFor="bot-container"
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {t("bots.computer.container")}
              <span className="text-xs text-ink-muted">{t("bots.computer.containerHint")}</span>
            </Label>
          </div>
          <div className="flex items-start gap-2">
            <RadioGroupItem id="bot-host" value="host" />
            <Label htmlFor="bot-host" className="font-normal">
              {t("bots.computer.host")}
            </Label>
          </div>
        </RadioGroup>
        {form.computer === "container" && !docker && (
          <p className="text-sm text-decide">{t("bots.computer.noDocker")}</p>
        )}
        {form.computer === "container" && (
          <Input
            aria-label={t("bots.computer.image")}
            placeholder={computers.data?.default_image ?? t("bots.computer.image")}
            value={form.image}
            onChange={(e) => set({ image: e.target.value })}
            className="max-w-sm"
          />
        )}
        {form.computer === "host" && (
          <div className="flex flex-col gap-2 rounded-md bg-decide-wash p-3 text-sm">
            <p>{t("bots.computer.hostWarning")}</p>
            <div className="flex items-center gap-2">
              <Checkbox
                id="bot-host-ok"
                checked={form.hostOk}
                onCheckedChange={(v) => set({ hostOk: v === true })}
              />
              <Label htmlFor="bot-host-ok" className="font-normal">
                {t("bots.computer.hostOk")}
              </Label>
            </div>
          </div>
        )}
      </fieldset>
      <div className="flex gap-2 sm:col-span-2">
        <Button
          type="submit"
          size="sm"
          disabled={!form.name.trim() || (form.computer === "host" && !form.hostOk)}
        >
          {editing ? t("bots.edit") : t("bots.new")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.panel.cancel")}
        </Button>
      </div>
    </form>
  );
}

/** Every bot with what it is doing now, and a form to add, edit or remove one. */
export function BotsRoster() {
  const bots = useBots();
  const [editing, setEditing] = useState<Bot | "new" | null>(null);
  const list = bots.list.data ?? [];
  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex items-start gap-3">
        <div className="flex flex-1 flex-col gap-1">
          <h1 className="text-xl font-medium">{t("layout.section.bots")}</h1>
          <p className="max-w-2xl text-sm text-ink-muted">{t("bots.about")}</p>
        </div>
        <Button asChild size="sm" variant="outline">
          <Link to="/bot-channels">{t("bots.channels.title")}</Link>
        </Button>
        <Button asChild size="sm" variant="outline">
          <Link to="/bot-gateways">{t("bots.gateways.manage")}</Link>
        </Button>
        <Button size="sm" className="gap-1.5" onClick={() => setEditing("new")}>
          <Plus aria-hidden />
          {t("bots.new")}
        </Button>
      </div>
      {editing && (
        <BotForm
          key={editing === "new" ? "new" : editing.id}
          editing={editing === "new" ? null : editing}
          onDone={() => setEditing(null)}
        />
      )}
      {bots.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("bots.chat.opening")}
        </p>
      ) : list.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("bots.empty")}</p>
      ) : (
        <ul
          aria-label={t("layout.section.bots")}
          className="grid gap-3 md:grid-cols-2 xl:grid-cols-3"
        >
          {list.map((bot) => (
            <li key={bot.id} className="flex flex-col gap-3 rounded-lg border border-line p-4">
              <div className="flex items-center gap-2">
                <span
                  aria-hidden
                  className={cn(
                    "size-2 rounded-full",
                    botStateTone[bot.state] ?? botStateTone.idle,
                  )}
                />
                <Link
                  to="/bots/$id"
                  params={{ id: bot.id }}
                  className="flex-1 font-medium hover:underline"
                >
                  {bot.name}
                </Link>
                <span className="text-xs text-ink-muted">{botStateLabel(bot.state)}</span>
              </div>
              <p className="line-clamp-2 text-sm text-ink-muted">{bot.persona}</p>
              <div className="flex flex-wrap gap-1">
                {bot.model && <Badge variant="secondary">{bot.model.model}</Badge>}
                <Badge variant="outline">{modeLabel(bot.approval_mode)}</Badge>
                {bot.connected_apps.map((app) => (
                  <Badge key={app} variant="outline">
                    {app}
                  </Badge>
                ))}
              </div>
              <div className="flex gap-1">
                <Button asChild size="sm" variant="outline">
                  <Link to="/bots/$id" params={{ id: bot.id }}>
                    {t("bots.chat.open")}
                  </Link>
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("bots.edit")} ${bot.name}`}
                  onClick={() => setEditing(bot)}
                >
                  <Pencil />
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("bots.confirmRemove")} ${bot.name}`}
                  onClick={() =>
                    window.confirm(`${t("bots.confirmRemove")}? ${t("bots.removeNote")}`) &&
                    bots.remove.mutate(bot.id)
                  }
                >
                  <Trash2 />
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
