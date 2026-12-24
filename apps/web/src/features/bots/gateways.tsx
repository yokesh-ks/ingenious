import { Pencil, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { Switch } from "@/components/ui/switch";
import { relative, t } from "@/i18n";
import type { Gateway } from "@/protocol";
import { useBots, useGatewayPeople, useGateways } from "./api";
import { PLATFORMS, type Platform, platformLabel } from "./labels";

type Field = { key: string; label: () => string; required: boolean; type?: string };

// i18n: not translatable (setting names the host takes; labels are keys).
const FIELDS: Partial<Record<Platform, Field[]>> = {
  email: [
    { key: "address", label: () => t("bots.gateways.mail.address"), required: true, type: "email" },
    { key: "username", label: () => t("bots.gateways.mail.username"), required: false },
    { key: "imap_host", label: () => t("bots.gateways.mail.imapHost"), required: true },
    {
      key: "imap_port",
      label: () => t("bots.gateways.mail.imapPort"),
      required: false,
      type: "number",
    },
    { key: "smtp_host", label: () => t("bots.gateways.mail.smtpHost"), required: true },
    {
      key: "smtp_port",
      label: () => t("bots.gateways.mail.smtpPort"),
      required: false,
      type: "number",
    },
  ],
  whatsapp: [
    {
      key: "phone_number_id",
      label: () => t("bots.gateways.whatsapp.phoneNumberId"),
      required: true,
    },
  ],
  signal: [
    { key: "number", label: () => t("bots.gateways.signal.number"), required: true },
    {
      key: "service",
      label: () => t("bots.gateways.signal.service"),
      required: false,
      type: "url",
    },
  ],
};

function tokenWords(platform: string): { label: string; hint: string } {
  switch (platform) {
    case "discord":
      return { label: t("bots.gateways.tokenDiscord"), hint: t("bots.gateways.tokenHintDiscord") };
    case "slack":
      return { label: t("bots.gateways.tokenSlack"), hint: t("bots.gateways.tokenHintSlack") };
    case "email":
      return {
        label: t("bots.gateways.mail.password"),
        hint: t("bots.gateways.mail.passwordHint"),
      };
    case "whatsapp":
      return {
        label: t("bots.gateways.whatsapp.token"),
        hint: t("bots.gateways.whatsapp.tokenHint"),
      };
    case "signal":
      return { label: t("bots.gateways.signal.token"), hint: t("bots.gateways.signal.tokenHint") };
    default:
      return { label: t("bots.gateways.token"), hint: t("bots.gateways.tokenHint") };
  }
}

function about(platform: string): string | null {
  switch (platform) {
    case "email":
      return t("bots.gateways.mail.about");
    case "whatsapp":
      return t("bots.gateways.whatsapp.about");
    case "signal":
      return t("bots.gateways.signal.about");
    default:
      return null;
  }
}

function GatewayForm({ editing, onDone }: { editing: Gateway | null; onDone: () => void }) {
  const gateways = useGateways();
  const bots = useBots();
  const [platform, setPlatform] = useState<string>(editing?.platform ?? "telegram");
  const [name, setName] = useState(editing?.name ?? "");
  const [bot, setBot] = useState(editing?.bot_id ?? "");
  const [token, setToken] = useState("");
  const [appToken, setAppToken] = useState("");
  const [enabled, setEnabled] = useState(editing?.enabled ?? true);
  const [access, setAccess] = useState(editing?.access ?? "pairing");
  const [settings, setSettings] = useState<Record<string, string>>({ ...editing?.settings });
  const fields = FIELDS[platform as Platform] ?? [];
  const words = tokenWords(platform);
  const creating = editing === null;
  const needsToken = creating && platform !== "signal";
  const ready =
    name.trim() &&
    bot &&
    (!needsToken || token.trim()) &&
    fields.every((f) => !f.required || settings[f.key]?.trim());
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!ready) return;
    const body = {
      platform: creating ? platform : null,
      name: name.trim(),
      bot_id: bot,
      token: token.trim() || null,
      enabled,
      access,
      app_token: appToken.trim() || null,
      settings:
        fields.length > 0
          ? Object.fromEntries(fields.map((f) => [f.key, (settings[f.key] ?? "").trim()]))
          : null,
    };
    if (editing) gateways.save.mutate({ id: editing.id, body }, { onSuccess: onDone });
    else gateways.create.mutate(body, { onSuccess: onDone });
  };
  const explain = about(platform);
  return (
    <form
      onSubmit={submit}
      aria-label={creating ? t("bots.gateways.new") : t("bots.gateways.edit")}
      className="flex max-w-2xl flex-col gap-3 rounded-lg border border-line p-4"
    >
      {creating && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="gateway-platform">{t("bots.gateways.platform")}</Label>
          <Select value={platform} onValueChange={setPlatform}>
            <SelectTrigger id="gateway-platform" className="w-56">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {PLATFORMS.map((p) => (
                <SelectItem key={p} value={p}>
                  {platformLabel(p)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
      {explain && <p className="text-sm text-ink-muted">{explain}</p>}
      <Input
        aria-label={t("bots.name")}
        placeholder={t("bots.name")}
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="gateway-bot">{t("bots.gateways.bot")}</Label>
        <Select value={bot || undefined} onValueChange={setBot}>
          <SelectTrigger id="gateway-bot" className="w-56">
            <SelectValue placeholder={t("bots.channels.pickBot")} />
          </SelectTrigger>
          <SelectContent>
            {(bots.list.data ?? []).map((b) => (
              <SelectItem key={b.id} value={b.id}>
                {b.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {fields.map((f) => (
        <div key={f.key} className="flex flex-col gap-1.5">
          <Label htmlFor={`gateway-${f.key}`}>{f.label()}</Label>
          <Input
            id={`gateway-${f.key}`}
            type={f.type ?? "text"}
            required={f.required}
            value={settings[f.key] ?? ""}
            onChange={(e) => setSettings((now) => ({ ...now, [f.key]: e.target.value }))}
          />
        </div>
      ))}
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="gateway-token">{words.label}</Label>
        <Input
          id="gateway-token"
          type="password"
          autoComplete="off"
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
        <span className="text-xs text-ink-faint">
          {creating ? words.hint : t("bots.gateways.tokenKeep")}
        </span>
      </div>
      {(platform === "slack" || platform === "whatsapp") && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="gateway-app-token">
            {platform === "whatsapp"
              ? t("bots.gateways.whatsapp.appSecret")
              : t("bots.gateways.appToken")}
          </Label>
          <Input
            id="gateway-app-token"
            type="password"
            autoComplete="off"
            value={appToken}
            onChange={(e) => setAppToken(e.target.value)}
          />
          <span className="text-xs text-ink-faint">
            {platform === "whatsapp"
              ? t("bots.gateways.whatsapp.appSecretHint")
              : t("bots.gateways.appTokenHint")}
          </span>
        </div>
      )}
      {editing?.platform === "whatsapp" && (
        <div className="flex flex-col gap-1 rounded-md bg-surface-sunken p-3 text-sm">
          <span className="text-xs text-ink-muted">{t("bots.gateways.whatsapp.webhook")}</span>
          <code className="break-all">{`${window.location.origin}/api/hooks/whatsapp/${encodeURIComponent(editing.id)}`}</code>
          <span className="text-xs text-ink-muted">{t("bots.gateways.whatsapp.verifyToken")}</span>
          <code>{editing.settings.verify_token ?? ""}</code>
          <span className="text-xs text-ink-faint">{t("bots.gateways.whatsapp.webhookHint")}</span>
        </div>
      )}
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">{t("bots.gateways.access")}</legend>
        <RadioGroup value={access} onValueChange={setAccess}>
          <div className="flex items-start gap-2">
            <RadioGroupItem id="gateway-pairing" value="pairing" />
            <Label
              htmlFor="gateway-pairing"
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {t("bots.gateways.pairing")}
              <span className="text-xs text-ink-muted">{t("bots.gateways.pairingHint")}</span>
            </Label>
          </div>
          <div className="flex items-start gap-2">
            <RadioGroupItem id="gateway-allowlist" value="allowlist" />
            <Label
              htmlFor="gateway-allowlist"
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {t("bots.gateways.allowlist")}
              <span className="text-xs text-ink-muted">{t("bots.gateways.allowlistHint")}</span>
            </Label>
          </div>
        </RadioGroup>
      </fieldset>
      <div className="flex items-center gap-2">
        <Switch id="gateway-enabled" checked={enabled} onCheckedChange={setEnabled} />
        <Label htmlFor="gateway-enabled">{t("bots.gateways.enabled")}</Label>
      </div>
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={!ready}>
          {creating ? t("bots.gateways.new") : t("bots.gateways.edit")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          {t("work.panel.cancel")}
        </Button>
      </div>
    </form>
  );
}

function People({ gateway }: { gateway: Gateway }) {
  const people = useGatewayPeople(gateway.id);
  const pairings = people.pairings.data ?? [];
  const senders = people.senders.data ?? [];
  const chats = people.chats.data ?? [];
  return (
    <div className="grid gap-4 border-t border-line pt-3 md:grid-cols-2">
      <section aria-label={t("bots.gateways.people")} className="flex flex-col gap-2">
        <h3 className="text-sm font-medium">{t("bots.gateways.people")}</h3>
        {pairings.map((p) => (
          <div
            key={p.code}
            className="flex items-center gap-2 rounded-md bg-decide-wash px-2 py-1.5 text-sm"
          >
            <span className="flex-1">
              {t("bots.gateways.wants", { name: p.name, code: p.code })}
            </span>
            <Button size="xs" onClick={() => people.approve.mutate(p.code)}>
              {t("bots.gateways.approve")}
            </Button>
            <Button size="xs" variant="ghost" onClick={() => people.decline.mutate(p.code)}>
              {t("bots.gateways.decline")}
            </Button>
          </div>
        ))}
        {senders.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("bots.gateways.noPeople")}</p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {senders.map((s) => (
              <li key={s.sender} className="flex items-center gap-2">
                <span className="flex-1">{s.name}</span>
                <span className="text-xs text-ink-faint">{relative(s.paired_at)}</span>
                <Button
                  size="xs"
                  variant="ghost"
                  onClick={() => people.forgetSender.mutate(s.sender)}
                >
                  {t("bots.gateways.forget")}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section aria-label={t("bots.gateways.chats")} className="flex flex-col gap-2">
        <h3 className="text-sm font-medium">{t("bots.gateways.chats")}</h3>
        {chats.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("bots.gateways.noChats")}</p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {chats.map((c) => (
              <li key={c.chat} className="flex items-center gap-2">
                <span className="flex-1 truncate">{c.title}</span>
                <span className="text-xs text-ink-faint">{relative(c.last_at)}</span>
                <Button
                  size="xs"
                  variant="ghost"
                  title={t("bots.gateways.forgetHint")}
                  onClick={() => people.forgetChat.mutate(c.chat)}
                >
                  {t("bots.gateways.forget")}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/** Messaging gateways: a bot answering people in Telegram, Discord, Slack, email, WhatsApp or Signal. */
export function GatewaysPage() {
  const gateways = useGateways();
  const bots = useBots();
  const [editing, setEditing] = useState<Gateway | "new" | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const list = gateways.list.data ?? [];
  const botName = (id: string) =>
    bots.list.data?.find((b) => b.id === id)?.name ?? t("bots.channels.goneBot");
  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex items-start gap-3">
        <div className="flex flex-1 flex-col gap-1">
          <h1 className="text-xl font-medium">{t("bots.gateways.title")}</h1>
          <p className="max-w-2xl text-sm text-ink-muted">{t("bots.gateways.about")}</p>
        </div>
        <Button size="sm" className="gap-1.5" onClick={() => setEditing("new")}>
          <Plus aria-hidden />
          {t("bots.gateways.new")}
        </Button>
      </div>
      {editing && (
        <GatewayForm
          key={editing === "new" ? "new" : editing.id}
          editing={editing === "new" ? null : editing}
          onDone={() => setEditing(null)}
        />
      )}
      {list.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("bots.gateways.empty")}</p>
      ) : (
        <ul aria-label={t("bots.gateways.title")} className="flex max-w-4xl flex-col gap-2">
          {list.map((g) => (
            <li key={g.id} className="flex flex-col gap-3 rounded-lg border border-line p-3">
              <div className="flex items-center gap-3">
                <Badge variant="outline">{platformLabel(g.platform)}</Badge>
                <button
                  type="button"
                  className="flex flex-1 flex-col text-left"
                  aria-expanded={open === g.id}
                  onClick={() => setOpen((now) => (now === g.id ? null : g.id))}
                >
                  <span className="font-medium">{g.name}</span>
                  <span className="text-xs text-ink-muted">
                    {t("bots.gateways.answers", { bot: botName(g.bot_id), account: g.account })}
                  </span>
                </button>
                <Badge variant={g.enabled ? "secondary" : "outline"}>
                  {g.enabled ? t("bots.gateways.on") : t("bots.gateways.off")}
                </Badge>
                {g.status && (
                  <span className="max-w-48 truncate text-xs text-fault">{g.status}</span>
                )}
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("bots.gateways.edit")} ${g.name}`}
                  onClick={() => setEditing(g)}
                >
                  <Pencil />
                </Button>
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("bots.gateways.confirmRemove")} ${g.name}`}
                  onClick={() => gateways.remove.mutate(g.id)}
                >
                  <Trash2 />
                </Button>
              </div>
              {open === g.id && <People gateway={g} />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
