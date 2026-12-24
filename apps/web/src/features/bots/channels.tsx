import { Link } from "@tanstack/react-router";
import { ArrowLeft, Pencil, Plus, Send, Square, Trash2, X } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
import { number, relative, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { BotChannel, ResponderRule } from "@/protocol";
import { useBots, useChannelMessages, useChannels } from "./api";

const FIRST = "__first__";

function ChannelForm({ editing, onDone }: { editing: BotChannel | null; onDone: () => void }) {
  const channels = useChannels();
  const bots = useBots();
  const botList = bots.list.data ?? [];
  const [name, setName] = useState(editing?.name ?? "");
  const [instructions, setInstructions] = useState(editing?.instructions ?? "");
  const [folder, setFolder] = useState(editing?.folder ?? "");
  const [roster, setRoster] = useState<string[]>(editing?.roster ?? []);
  const [rules, setRules] = useState<Array<ResponderRule & { key: number }>>(
    (editing?.rules ?? []).map((r, i) => Object.assign({ key: i }, r)),
  );
  const [defaultBot, setDefaultBot] = useState(editing?.default_bot ?? FIRST);
  const [auto, setAuto] = useState(editing?.auto ?? false);
  const [turnLimit, setTurnLimit] = useState(String(editing?.turn_limit ?? 6));
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    const body = {
      name: name.trim(),
      instructions,
      folder: folder.trim() || null,
      roster,
      rules: rules
        .filter((r) => r.keyword.trim() && r.bot_id)
        .map(({ keyword, bot_id }) => ({ keyword: keyword.trim(), bot_id })),
      default_bot: defaultBot === FIRST ? null : defaultBot,
      auto,
      turn_limit: auto ? Math.min(20, Math.max(1, Number(turnLimit) || 6)) : null,
    };
    if (editing) channels.save.mutate({ id: editing.id, body }, { onSuccess: onDone });
    else channels.create.mutate(body, { onSuccess: onDone });
  };
  return (
    <form
      onSubmit={submit}
      aria-label={editing ? t("bots.channels.edit") : t("bots.channels.new")}
      className="flex max-w-2xl flex-col gap-3 rounded-lg border border-line p-4"
    >
      <Input
        aria-label={t("bots.name")}
        placeholder={t("bots.name")}
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <Textarea
        aria-label={t("bots.channels.instructions")}
        placeholder={t("bots.channels.instructionsHint")}
        value={instructions}
        onChange={(e) => setInstructions(e.target.value)}
      />
      <Input
        aria-label={t("bots.folder")}
        placeholder={t("bots.channels.folderHint")}
        value={folder}
        onChange={(e) => setFolder(e.target.value)}
      />
      <fieldset className="flex flex-col gap-1.5">
        <legend className="mb-1 text-sm font-medium">{t("bots.channels.roster")}</legend>
        {botList.map((bot) => (
          <div key={bot.id} className="flex items-center gap-2">
            <Checkbox
              id={`roster-${bot.id}`}
              checked={roster.includes(bot.id)}
              onCheckedChange={(on) =>
                setRoster((now) => (on ? [...now, bot.id] : now.filter((b) => b !== bot.id)))
              }
            />
            <Label htmlFor={`roster-${bot.id}`} className="font-normal">
              {bot.name}
            </Label>
          </div>
        ))}
      </fieldset>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="channel-default">{t("bots.channels.defaultBot")}</Label>
        <Select value={defaultBot} onValueChange={setDefaultBot}>
          <SelectTrigger id="channel-default" className="w-56">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={FIRST}>{t("bots.channels.firstBot")}</SelectItem>
            {botList
              .filter((b) => roster.includes(b.id))
              .map((b) => (
                <SelectItem key={b.id} value={b.id}>
                  {b.name}
                </SelectItem>
              ))}
          </SelectContent>
        </Select>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="text-sm font-medium">{t("bots.channels.rules")}</legend>
        <p className="text-xs text-ink-muted">{t("bots.channels.rulesHint")}</p>
        {rules.map((rule) => (
          <div key={rule.key} className="flex gap-2">
            <Input
              aria-label={t("bots.channels.keyword")}
              placeholder={t("bots.channels.keyword")}
              value={rule.keyword}
              onChange={(e) =>
                setRules((now) =>
                  now.map((r) => (r.key === rule.key ? { ...r, keyword: e.target.value } : r)),
                )
              }
              className="h-8"
            />
            <Select
              value={rule.bot_id || undefined}
              onValueChange={(v) =>
                setRules((now) => now.map((r) => (r.key === rule.key ? { ...r, bot_id: v } : r)))
              }
            >
              <SelectTrigger size="sm" aria-label={t("bots.channels.pickBot")} className="w-44">
                <SelectValue placeholder={t("bots.channels.pickBot")} />
              </SelectTrigger>
              <SelectContent>
                {botList.map((b) => (
                  <SelectItem key={b.id} value={b.id}>
                    {b.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("work.automations.removeCondition")}
              onClick={() => setRules((now) => now.filter((r) => r.key !== rule.key))}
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
          onClick={() => setRules((now) => [...now, { key: Date.now(), keyword: "", bot_id: "" }])}
        >
          {t("bots.channels.addRule")}
        </Button>
      </fieldset>
      <div className="flex items-center gap-2">
        <Switch id="channel-auto" checked={auto} onCheckedChange={setAuto} />
        <Label htmlFor="channel-auto">{t("bots.channels.auto")}</Label>
      </div>
      {auto && (
        <div className="flex flex-col gap-1.5">
          <p className="text-xs text-ink-muted">{t("bots.channels.autoHint")}</p>
          <Label htmlFor="channel-turns">{t("bots.channels.turnLimit")}</Label>
          <Input
            id="channel-turns"
            type="number"
            min={1}
            max={20}
            value={turnLimit}
            onChange={(e) => setTurnLimit(e.target.value)}
            className="w-24"
          />
        </div>
      )}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={!name.trim()}>
          {editing ? t("bots.channels.edit") : t("bots.channels.new")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.panel.cancel")}
        </Button>
      </div>
    </form>
  );
}

/** Places bots answer in, each with its own transcript, instructions, folder and roster. */
export function ChannelsPage() {
  const channels = useChannels();
  const [editing, setEditing] = useState<BotChannel | "new" | null>(null);
  const list = channels.list.data ?? [];
  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex items-start gap-3">
        <div className="flex flex-1 flex-col gap-1">
          <h1 className="text-xl font-medium">{t("bots.channels.title")}</h1>
          <p className="max-w-2xl text-sm text-ink-muted">{t("bots.channels.about")}</p>
        </div>
        <Button size="sm" className="gap-1.5" onClick={() => setEditing("new")}>
          <Plus aria-hidden />
          {t("bots.channels.new")}
        </Button>
      </div>
      {editing && (
        <ChannelForm
          key={editing === "new" ? "new" : editing.id}
          editing={editing === "new" ? null : editing}
          onDone={() => setEditing(null)}
        />
      )}
      {list.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("bots.channels.empty")}</p>
      ) : (
        <ul aria-label={t("bots.channels.title")} className="flex max-w-3xl flex-col gap-2">
          {list.map((c) => (
            <li
              key={c.id}
              className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
            >
              <Link
                to="/bot-channels/$id"
                params={{ id: c.id }}
                className="flex-1 font-medium hover:underline"
              >
                {c.name}
              </Link>
              {c.auto && (
                <Badge variant="secondary">
                  {t("bots.channels.autoBadge", { count: number(c.turn_limit) })}
                </Badge>
              )}
              <span className="text-xs text-ink-muted">{number(c.roster.length)}</span>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={`${t("bots.channels.edit")} ${c.name}`}
                onClick={() => setEditing(c)}
              >
                <Pencil />
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={`${t("bots.channels.confirmRemove")} ${c.name}`}
                onClick={() => channels.remove.mutate(c.id)}
              >
                <Trash2 />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** One channel: its transcript and a box to message it. */
export function ChannelPage({ id }: { id: string }) {
  const channels = useChannels();
  const bots = useBots();
  const channel = channels.list.data?.find((c) => c.id === id);
  const { messages, post, stop } = useChannelMessages(id);
  const [text, setText] = useState("");
  const answering = channel?.answering
    ? bots.list.data?.find((b) => b.id === channel.answering)?.name
    : null;
  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <Button asChild size="icon-sm" variant="ghost" aria-label={t("bots.channels.back")}>
          <Link to="/bot-channels">
            <ArrowLeft />
          </Link>
        </Button>
        <h1 className="flex-1 truncate font-medium">{channel?.name ?? t("bots.channels.title")}</h1>
      </header>
      <ol
        aria-label={channel?.name}
        className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-4"
      >
        {(messages.data ?? []).length === 0 && (
          <li className="text-sm text-ink-muted">{t("bots.channels.quiet")}</li>
        )}
        {(messages.data ?? []).map((m) => {
          const mine = !m.bot_id;
          return (
            <li
              key={m.id}
              className={cn("flex max-w-2xl flex-col gap-0.5", mine && "self-end items-end")}
            >
              <span className="text-xs text-ink-muted">
                {mine ? t("bots.channels.you") : (m.bot_name ?? t("bots.channels.goneBot"))} ·{" "}
                {relative(m.created_at)}
              </span>
              <p
                className={cn(
                  "rounded-lg px-3 py-2 text-sm whitespace-pre-wrap",
                  mine ? "bg-cobalt-wash" : "bg-surface-raised",
                )}
              >
                {m.text}
              </p>
            </li>
          );
        })}
      </ol>
      {answering && (
        <div className="flex items-center gap-2 px-4 pb-2 text-sm text-ink-muted">
          <span className="flex-1">{t("bots.channels.answering", { name: answering })}</span>
          <Button size="sm" variant="outline" className="gap-1.5" onClick={() => stop.mutate()}>
            <Square aria-hidden />
            {t("bots.channels.stop")}
          </Button>
        </div>
      )}
      <form
        className="flex gap-2 border-t border-line p-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (text.trim()) post.mutate(text.trim(), { onSuccess: () => setText("") });
        }}
      >
        <Input
          aria-label={t("bots.channels.placeholder")}
          placeholder={t("bots.channels.placeholder")}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <Button type="submit" className="gap-1.5" disabled={!text.trim()}>
          <Send aria-hidden />
          {t("bots.channels.send")}
        </Button>
      </form>
    </div>
  );
}
