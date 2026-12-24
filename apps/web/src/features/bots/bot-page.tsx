import { Link } from "@tanstack/react-router";
import { ArrowLeft, Mic, Pause, Play, Plus, Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { dateTime, number, relative, t } from "@/i18n";
import type { BotAuditEntry, ScheduleRule } from "@/protocol";
import { RuleEditor, ruleText } from "../scheduled/rule";
import { SessionView } from "../session/session-view";
import {
  AUDIT_PAGE,
  useAudit,
  useBotChat,
  useBotMemory,
  useBots,
  useRoutines,
  useSessionSearch,
  useVoice,
} from "./api";
import { auditActionLabel, botStateLabel } from "./labels";

function BotChat({ id }: { id: string }) {
  const chat = useBotChat(id);
  if (chat.isPending) {
    return (
      <p role="status" className="flex items-center gap-2 p-6 text-sm text-ink-muted">
        <Spinner />
        {t("bots.chat.opening")}
      </p>
    );
  }
  if (!chat.data) return null;
  return <SessionView key={chat.data.id} sessionId={chat.data.id} />;
}

function Routines({ id }: { id: string }) {
  const routines = useRoutines(id);
  const [name, setName] = useState("");
  const [prompt, setPrompt] = useState("");
  const [rule, setRule] = useState<ScheduleRule>({ kind: "daily", hour: 9, minute: 0 });
  const list = routines.list.data ?? [];
  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("bots.routines.about")}</p>
      <form
        aria-label={t("bots.routines.new")}
        className="flex max-w-2xl flex-col gap-3 rounded-lg border border-line p-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim() || !prompt.trim()) return;
          routines.create.mutate(
            { name: name.trim(), prompt, rule },
            {
              onSuccess: () => {
                setName("");
                setPrompt("");
              },
            },
          );
        }}
      >
        <Input
          aria-label={t("bots.name")}
          placeholder={t("bots.routines.new")}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <Textarea
          aria-label={t("scheduled.scheduleForm.prompt")}
          placeholder={t("scheduled.scheduleForm.prompt")}
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
        />
        <RuleEditor id="routine" rule={rule} onChange={setRule} />
        <Button
          type="submit"
          size="sm"
          className="gap-1.5 self-start"
          disabled={!name.trim() || !prompt.trim()}
        >
          <Plus aria-hidden />
          {t("bots.routines.new")}
        </Button>
      </form>
      <h2 className="text-sm font-medium">
        {t("bots.routines.title", { count: number(list.length) })}
      </h2>
      <ul className="flex max-w-2xl flex-col gap-2">
        {list.map((r) => (
          <li
            key={r.id}
            className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-sm font-medium">{r.name}</span>
              <span className="text-xs text-ink-muted">{ruleText(r.rule)}</span>
            </span>
            <Button
              size="sm"
              variant="outline"
              className="gap-1.5"
              onClick={() => routines.toggle.mutate({ schedule: r.id, paused: r.paused })}
            >
              {r.paused ? <Play aria-hidden /> : <Pause aria-hidden />}
              {r.paused ? t("web.bots.resume") : t("web.bots.pause")}
            </Button>
          </li>
        ))}
      </ul>
      <Link to="/scheduled" className="text-sm text-cobalt hover:underline">
        {t("bots.routines.all")}
      </Link>
    </div>
  );
}

function Memory({ id }: { id: string }) {
  const { memory, saveProfile, removeEntry } = useBotMemory(id);
  const [profile, setProfile] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState("");
  const search = useSessionSearch(id, asked);
  const data = memory.data;
  return (
    <div className="flex max-w-3xl flex-col gap-6 p-4">
      <p className="text-sm text-ink-muted">{t("bots.memory.about")}</p>
      <section className="flex flex-col gap-2">
        <Label htmlFor="bot-profile">{t("bots.memory.profile")}</Label>
        <Textarea
          id="bot-profile"
          rows={4}
          placeholder={t("bots.memory.profileHint")}
          value={profile ?? data?.profile ?? ""}
          onChange={(e) => {
            setProfile(e.target.value);
            setSaved(false);
          }}
        />
        <div className="flex items-center gap-3">
          <Button
            size="sm"
            disabled={profile === null}
            onClick={() => saveProfile.mutate(profile ?? "", { onSuccess: () => setSaved(true) })}
          >
            {t("bots.memory.saveProfile")}
          </Button>
          {saved && (
            <span role="status" className="text-sm text-done">
              {t("bots.memory.profileSaved")}
            </span>
          )}
        </div>
      </section>
      <section aria-label={t("bots.memory.entries")} className="flex flex-col gap-2">
        <h2 className="text-sm font-medium">{t("bots.memory.entries")}</h2>
        {data && data.entries.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("bots.memory.none")}</p>
        ) : (
          <ul className="flex flex-col gap-1">
            {(data?.entries ?? []).map((entry) => (
              <li key={entry.id} className="flex items-start gap-2 text-sm">
                <span className="flex-1">{entry.text}</span>
                <Button
                  size="icon-xs"
                  variant="ghost"
                  aria-label={t("wiki.delete")}
                  onClick={() => removeEntry.mutate(entry.id)}
                >
                  <Trash2 />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section className="flex flex-col gap-2">
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            setAsked(query.trim());
          }}
        >
          <Input
            type="search"
            aria-label={t("bots.memory.search")}
            placeholder={t("bots.memory.searchHint")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <Button type="submit" size="sm" variant="outline">
            {t("bots.memory.find")}
          </Button>
        </form>
        {asked &&
          (search.data && search.data.length === 0 ? (
            <p className="text-sm text-ink-muted">{t("bots.memory.noMatches")}</p>
          ) : (
            <ul className="flex flex-col gap-2">
              {(search.data ?? []).map((m) => (
                <li key={m.session_id} className="flex flex-col gap-0.5 text-sm">
                  <span className="font-medium">{m.title}</span>
                  <span className="text-ink-muted">
                    {m.excerpt.map((part, i) =>
                      part.hit ? (
                        // oxlint-disable-next-line react/no-array-index-key -- excerpt parts have no identity of their own
                        <mark key={i} className="bg-decide-wash text-ink">
                          {part.text}
                        </mark>
                      ) : (
                        part.text
                      ),
                    )}
                  </span>
                </li>
              ))}
            </ul>
          ))}
      </section>
    </div>
  );
}

/** Hold to talk: what was heard goes to the bot's chat, and the reply can be spoken back. */
function Voice({ id }: { id: string }) {
  const voice = useVoice(id);
  const [speak, setSpeak] = useState(true);
  const [listening, setListening] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const recorder = useRef<MediaRecorder | null>(null);
  const start = async () => {
    setError(null);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const chunks: Blob[] = [];
      const rec = new MediaRecorder(stream);
      rec.ondataavailable = (e) => chunks.push(e.data);
      rec.onstop = () => {
        for (const track of stream.getTracks()) track.stop();
        const type = rec.mimeType || "audio/webm";
        const format = type.includes("ogg") ? "ogg" : "webm";
        voice.mutate(
          { audio: new Blob(chunks, { type }), format, speak },
          {
            onSuccess: (reply) => {
              if (reply.audio)
                void new Audio(`data:audio/mpeg;base64,${reply.audio}`)
                  .play()
                  .catch(() => undefined);
            },
          },
        );
      };
      rec.start();
      recorder.current = rec;
      setListening(true);
    } catch (e) {
      setError(t("bots.voice.micFailed", { why: e instanceof Error ? e.message : String(e) }));
    }
  };
  const stop = () => {
    recorder.current?.stop();
    recorder.current = null;
    setListening(false);
  };
  const reply = voice.data;
  return (
    <div className="flex max-w-2xl flex-col gap-4 p-4">
      <div className="flex items-center gap-3">
        <Button
          size="lg"
          variant={listening ? "secondary" : "default"}
          className="gap-2"
          onPointerDown={() => void start()}
          onPointerUp={stop}
          onPointerLeave={() => listening && stop()}
          disabled={voice.isPending}
        >
          <Mic aria-hidden />
          {listening
            ? t("bots.voice.listening")
            : voice.isPending
              ? t("bots.voice.sending")
              : t("bots.voice.hold")}
        </Button>
        <div className="flex items-center gap-2">
          <Switch id="bot-speak" checked={speak} onCheckedChange={setSpeak} />
          <Label htmlFor="bot-speak">{t("bots.voice.speakReplies")}</Label>
        </div>
      </div>
      {error && (
        <p role="alert" className="text-sm text-fault">
          {error}
        </p>
      )}
      {voice.isError && (
        <p role="alert" className="text-sm text-fault">
          {t("bots.voice.notSetUp")}
        </p>
      )}
      {reply && (
        <div className="flex flex-col gap-1 text-sm">
          <p className="text-ink-muted">{t("bots.voice.heard", { text: reply.heard })}</p>
          <p>{reply.reply}</p>
          <p className="text-xs text-ink-faint">
            {t("bots.voice.provider", { name: reply.provider })}
          </p>
          {reply.speak_error && (
            <p className="text-xs text-fault">
              {t("bots.voice.speakFailed", { why: reply.speak_error })}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

const auditColumns = dataColumns<BotAuditEntry>();
const auditColumnList = [
  auditColumns.accessor("at", {
    header: t("web.bots.when"),
    cell: (c) => <span title={dateTime(c.getValue())}>{relative(c.getValue())}</span>,
  }),
  auditColumns.accessor("actor", {
    header: t("web.bots.who"),
    cell: (c) => (c.getValue() === "user" ? t("bots.audit.byYou") : t("bots.audit.byBot")),
  }),
  auditColumns.accessor("action", {
    header: t("web.bots.action"),
    cell: (c) => auditActionLabel(c.getValue()),
  }),
  auditColumns.accessor("target", {
    header: t("web.bots.target"),
    cell: (c) => <span className="font-mono text-xs">{c.getValue()}</span>,
  }),
  auditColumns.accessor("detail", {
    header: t("web.bots.detail"),
    cell: (c) => <span className="block max-w-96 truncate text-ink-muted">{c.getValue()}</span>,
  }),
];

function Audit({ id }: { id: string }) {
  const { first, older, download } = useAudit(id);
  const rows = first.data ?? [];
  const last = rows.at(-1);
  return (
    <div className="flex flex-col gap-3 p-4">
      <div className="flex items-center gap-2">
        <p className="flex-1 text-sm text-ink-muted">{t("bots.audit.about")}</p>
        <Button size="sm" variant="outline" onClick={() => void first.refetch()}>
          {t("bots.audit.refresh")}
        </Button>
        <Button size="sm" variant="outline" onClick={() => void download()}>
          {t("bots.audit.export")}
        </Button>
      </div>
      <DataTable
        data={rows}
        columns={auditColumnList}
        getRowId={(r) => String(r.id)}
        label={t("bots.audit.title")}
        loading={first.isPending}
        empty={t("bots.audit.none")}
        searchPlaceholder={t("web.bots.searchAudit")}
        facets={[
          {
            columnId: "action",
            title: t("web.bots.action"),
            options: [
              "tool_call",
              "approval_requested",
              "approval_approve",
              "approval_deny",
              "approval_always_allow",
              "message_sent",
            ].map((value) => ({ value, label: auditActionLabel(value) })),
          },
        ]}
        pageSizes={[50, 100]}
      />
      {last && rows.length % AUDIT_PAGE === 0 && (
        <Button
          size="sm"
          variant="ghost"
          className="self-start"
          disabled={older.isPending}
          onClick={() => older.mutate(last.id)}
        >
          {t("bots.audit.older")}
        </Button>
      )}
    </div>
  );
}

/** One bot: its chat, routines, memory, voice and audit log. */
export function BotPage({ id }: { id: string }) {
  const bots = useBots();
  const bot = bots.list.data?.find((b) => b.id === id);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <Button asChild size="icon-sm" variant="ghost" aria-label={t("bots.chat.back")}>
          <Link to="/bots">
            <ArrowLeft />
          </Link>
        </Button>
        <h1 className="flex-1 truncate font-medium">{bot?.name ?? t("layout.section.bots")}</h1>
        {bot && <span className="text-xs text-ink-muted">{botStateLabel(bot.state)}</span>}
      </header>
      <Tabs defaultValue="chat" className="flex min-h-0 flex-1 flex-col gap-0">
        <TabsList className="m-2 self-start">
          <TabsTrigger value="chat">{t("bots.chat.open")}</TabsTrigger>
          <TabsTrigger value="routines">{t("web.bots.routines")}</TabsTrigger>
          <TabsTrigger value="memory">{t("web.bots.memory")}</TabsTrigger>
          <TabsTrigger value="voice">{t("web.bots.voice")}</TabsTrigger>
          <TabsTrigger value="audit">{t("bots.audit.title")}</TabsTrigger>
        </TabsList>
        <TabsContent value="chat" className="flex min-h-0 flex-1 border-t border-line">
          <BotChat id={id} />
        </TabsContent>
        <TabsContent value="routines" className="min-h-0 flex-1 overflow-auto border-t border-line">
          <Routines id={id} />
        </TabsContent>
        <TabsContent value="memory" className="min-h-0 flex-1 overflow-auto border-t border-line">
          <Memory id={id} />
        </TabsContent>
        <TabsContent value="voice" className="min-h-0 flex-1 overflow-auto border-t border-line">
          <Voice id={id} />
        </TabsContent>
        <TabsContent value="audit" className="min-h-0 flex-1 overflow-auto border-t border-line">
          <Audit id={id} />
        </TabsContent>
      </Tabs>
    </div>
  );
}
