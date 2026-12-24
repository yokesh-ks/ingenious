import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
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
import { Textarea } from "@/components/ui/textarea";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import type {
  SaveSpeechSettings,
  SaveWidgetSettings,
  SearchEngines,
  SearchHistoryEntry,
  SpeechSettings,
  WebFetchMode,
  WebFetchOutcome,
  WebFetchPolicy,
  WebFetchRecord,
  WidgetSettings,
} from "@/protocol";
import { Block, lines, Problem, Reading, Saved } from "./parts";

const enc = encodeURIComponent;

function useSetting<T, B = T>(path: string) {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.detail("settings", path);
  return {
    read: useQuery({ queryKey: key, queryFn: () => host.get<T>(path) }),
    save: useMutation({
      mutationFn: (body: B) => host.put<T>(path, body),
      onSuccess: (next) => queries.setQueryData(key, next),
    }),
  };
}

const OUTCOME: Record<WebFetchOutcome, () => string> = {
  fetched: () => t("settings.webfetch.outcome.fetched"),
  cached: () => t("settings.webfetch.outcome.cached"),
  blocked: () => t("settings.webfetch.outcome.blocked"),
  declined: () => t("settings.webfetch.outcome.declined"),
  failed: () => t("settings.webfetch.outcome.failed"),
};

function DomainList({
  id,
  label,
  hint,
  value,
  set,
}: {
  id: string;
  label: string;
  hint: string;
  value: string;
  set: (v: string) => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor={id}>{label}</Label>
      <span className="text-xs text-ink-muted">{hint}</span>
      <Textarea
        id={id}
        rows={3}
        className="font-mono text-xs"
        placeholder={t("settings.webfetch.onePerLine")}
        value={value}
        onChange={(e) => set(e.target.value)}
      />
    </div>
  );
}

function WebFetchForm({ policy }: { policy: WebFetchPolicy }) {
  const { save } = useSetting<WebFetchPolicy>("/api/settings/web-fetch");
  const [mode, setMode] = useState<WebFetchMode>(policy.mode);
  const [allow, setAllow] = useState(policy.allow.join("\n"));
  const [deny, setDeny] = useState(policy.deny.join("\n"));
  const [ask, setAsk] = useState(policy.ask.join("\n"));
  const [minutes, setMinutes] = useState(String(policy.cache_minutes));
  const [size, setSize] = useState(String(policy.max_kb));
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <form
      aria-label={t("settings.webfetch.title")}
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (!/^\d+$/.test(minutes.trim()) || !/^\d+$/.test(size.trim()))
          return setProblem(t("settings.webfetch.whole"));
        setProblem(null);
        save.mutate({
          mode,
          allow: lines(allow),
          deny: lines(deny),
          ask: lines(ask),
          cache_minutes: Number(minutes),
          max_kb: Number(size),
        });
      }}
    >
      <p className="text-sm text-ink-muted">{t("settings.webfetch.description")}</p>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">{t("settings.webfetch.modeLabel")}</legend>
        <RadioGroup value={mode} onValueChange={(v) => setMode(v as WebFetchMode)}>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="wf-any" value="any_site" />
            <Label htmlFor="wf-any" className="font-normal">
              {t("settings.webfetch.anySite")}
            </Label>
          </div>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="wf-allowed" value="allowed_only" />
            <Label htmlFor="wf-allowed" className="font-normal">
              {t("settings.webfetch.allowedOnly")}
            </Label>
          </div>
        </RadioGroup>
      </fieldset>
      <div className="grid gap-3 md:grid-cols-3">
        <DomainList
          id="wf-allow"
          label={t("settings.webfetch.allow")}
          hint={t("settings.webfetch.allowHint")}
          value={allow}
          set={setAllow}
        />
        <DomainList
          id="wf-deny"
          label={t("settings.webfetch.deny")}
          hint={t("settings.webfetch.denyHint")}
          value={deny}
          set={setDeny}
        />
        <DomainList
          id="wf-ask"
          label={t("settings.webfetch.ask")}
          hint={t("settings.webfetch.askHint")}
          value={ask}
          set={setAsk}
        />
      </div>
      <div className="flex flex-wrap gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="wf-minutes">{t("settings.webfetch.cacheMinutes")}</Label>
          <Input
            id="wf-minutes"
            inputMode="numeric"
            value={minutes}
            onChange={(e) => setMinutes(e.target.value)}
            className="w-28"
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="wf-size">{t("settings.webfetch.maxKb")}</Label>
          <Input
            id="wf-size"
            inputMode="numeric"
            value={size}
            onChange={(e) => setSize(e.target.value)}
            className="w-28"
          />
        </div>
      </div>
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {t("settings.webfetch.save")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.webfetch.saved")} />
      </div>
      <Problem error={problem ?? save.error} />
    </form>
  );
}

export function WebFetch() {
  const host = useHost();
  const { read } = useSetting<WebFetchPolicy>("/api/settings/web-fetch");
  const audit = useQuery({
    queryKey: hostKeys.list("web-fetch-audit"),
    queryFn: () => host.get<WebFetchRecord[]>("/api/settings/web-fetch/audit?limit=50"),
  });
  if (!read.data) return <Reading text={t("common.loading")} />;
  return (
    <div className="flex flex-col gap-5">
      <WebFetchForm policy={read.data} />
      <Block title={t("settings.webfetch.auditTitle")}>
        {(audit.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">{t("settings.webfetch.auditEmpty")}</p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {(audit.data ?? []).map((r) => (
              <li key={`${r.at}-${r.url}`} className="flex gap-3">
                <span className="w-24 shrink-0 text-xs text-ink-faint">{relative(r.at)}</span>
                <span className="w-24 shrink-0 text-xs text-ink-muted">{OUTCOME[r.outcome]()}</span>
                <span className="min-w-0 truncate font-mono text-xs">{r.url}</span>
              </li>
            ))}
          </ul>
        )}
      </Block>
    </div>
  );
}

/** Engines whose name, shortcut or category holds the filter. */
export const matchingEngines = (engines: SearchEngines["engines"], filter: string) => {
  const f = filter.trim().toLowerCase();
  return f
    ? engines.filter((e) =>
        `${e.name} ${e.shortcut} ${e.categories.join(" ")}`.toLowerCase().includes(f),
      )
    : engines;
};

const historyKind = (k: string) =>
  k === "images"
    ? t("settings.search.historyImages")
    : k === "videos"
      ? t("settings.search.historyVideos")
      : t("settings.search.historyWeb");

export function Search() {
  const host = useHost();
  const queries = useQueryClient();
  const { read, save } = useSetting<SearchEngines, { url: string | null }>("/api/settings/search");
  const toggle = useMutation({
    mutationFn: ({ name, enabled }: { name: string; enabled: boolean }) =>
      host.put<SearchEngines>(`/api/settings/search/engines/${enc(name)}`, { enabled }),
    onSuccess: (next) =>
      queries.setQueryData(hostKeys.detail("settings", "/api/settings/search"), next),
  });
  const history = useQuery({
    queryKey: hostKeys.list("search-history"),
    queryFn: () => host.get<SearchHistoryEntry[]>("/api/search-history"),
  });
  const refreshHistory = () =>
    void queries.invalidateQueries({ queryKey: hostKeys.list("search-history") });
  const clear = useMutation({
    mutationFn: () => host.delete("/api/search-history"),
    onSuccess: refreshHistory,
  });
  const forget = useMutation({
    mutationFn: (id: number) => host.delete(`/api/search-history/${id}`),
    onSuccess: refreshHistory,
  });
  const [url, setUrl] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  if (!read.data) return <Reading text={t("common.loading")} />;
  const typed = url ?? read.data.url ?? "";
  const engines = read.data.engines;
  return (
    <div className="flex flex-col gap-5">
      <p className="text-sm text-ink-muted">{t("settings.search.description")}</p>
      <form
        className="flex flex-col gap-1.5"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate({ url: typed.trim() || null });
        }}
      >
        <Label htmlFor="searx-url">{t("settings.search.instance")}</Label>
        <div className="flex gap-2">
          <Input
            id="searx-url"
            type="url"
            value={typed}
            onChange={(e) => setUrl(e.target.value)}
            className="max-w-md"
            placeholder={t("web.settings.searxExample")}
          />
          <Button type="submit" disabled={save.isPending}>
            {t("settings.rules.save")}
          </Button>
        </div>
        <span className="text-xs text-ink-faint">{t("settings.search.instanceHint")}</span>
        <Problem error={save.error} />
      </form>
      {read.data.problem && (
        <p className="text-sm text-decide">
          {t("settings.search.unreachable", { reason: read.data.problem })}
        </p>
      )}
      {engines.length > 0 && (
        <Block
          title={t("settings.search.enginesOn", {
            on: String(engines.filter((x) => x.enabled).length),
            total: String(engines.length),
          })}
        >
          <Input
            type="search"
            aria-label={t("settings.search.filter")}
            placeholder={t("settings.search.filter")}
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            className="h-8 max-w-xs"
          />
          <ul className="grid max-h-80 gap-1 overflow-auto sm:grid-cols-2">
            {matchingEngines(engines, filter).map((engine) => (
              <li key={engine.name} className="flex items-center gap-2 text-sm">
                <Switch
                  checked={engine.enabled}
                  aria-label={engine.name}
                  onCheckedChange={(enabled) => toggle.mutate({ name: engine.name, enabled })}
                />
                <span className="flex-1 truncate">{engine.name}</span>
                <span className="text-xs text-ink-faint">{engine.categories.join(", ")}</span>
              </li>
            ))}
          </ul>
          <Problem error={toggle.error} />
        </Block>
      )}
      <Block title={t("settings.search.history")} about={t("settings.search.historyHint")}>
        {(history.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">{t("settings.search.historyEmpty")}</p>
        ) : (
          <>
            <ul className="flex flex-col gap-1">
              {(history.data ?? []).map((h) => (
                <li key={h.id} className="flex items-center gap-3 text-sm">
                  <span className="w-16 shrink-0 text-xs text-ink-muted">
                    {historyKind(h.kind)}
                  </span>
                  <span className="flex-1 truncate">{h.query}</span>
                  <span className="text-xs text-ink-faint">{relative(h.at)}</span>
                  <Button size="xs" variant="ghost" onClick={() => forget.mutate(h.id)}>
                    {t("settings.search.historyForget")}
                  </Button>
                </li>
              ))}
            </ul>
            <Button
              size="sm"
              variant="outline"
              className="self-start"
              disabled={clear.isPending}
              onClick={() => clear.mutate()}
            >
              {t("settings.search.historyClear")}
            </Button>
          </>
        )}
      </Block>
    </div>
  );
}

const OPENAI = "openai";
const CUSTOM = "custom";
const OFF = "__off__";

function VoiceForm({ saved }: { saved: SpeechSettings }) {
  const { save } = useSetting<SpeechSettings, SaveSpeechSettings>("/api/speech");
  const [provider, setProvider] = useState(saved.provider ?? OFF);
  const [baseUrl, setBaseUrl] = useState(saved.base_url);
  const [transcribe, setTranscribe] = useState(saved.transcribe_model);
  const [speak, setSpeak] = useState(saved.speak_model);
  const [voice, setVoice] = useState(saved.voice);
  const [key, setKey] = useState("");
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        save.mutate(
          {
            provider: provider === OFF ? null : provider,
            base_url: baseUrl.trim(),
            transcribe_model: transcribe.trim(),
            speak_model: speak.trim(),
            voice: voice.trim(),
            key: key.trim() || null,
          },
          { onSuccess: () => setKey("") },
        );
      }}
    >
      <p className="text-sm text-ink-muted">{t("settings.voice.description")}</p>
      <p className="text-sm">
        {saved.provider
          ? t("settings.voice.inUse", { name: saved.name ?? saved.provider })
          : t("settings.voice.off")}
      </p>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="voice-provider">{t("settings.voice.provider")}</Label>
        <Select value={provider} onValueChange={setProvider}>
          <SelectTrigger id="voice-provider" className="w-72">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={OFF}>{t("settings.voice.none")}</SelectItem>
            <SelectItem value={OPENAI}>{t("settings.voice.openai")}</SelectItem>
            <SelectItem value={CUSTOM}>{t("settings.voice.custom")}</SelectItem>
          </SelectContent>
        </Select>
        {provider === OPENAI && (
          <span className="text-xs text-ink-faint">{t("settings.voice.openaiHint")}</span>
        )}
      </div>
      {provider !== OFF && (
        <div className="grid gap-3 sm:grid-cols-2">
          {provider === CUSTOM && (
            <div className="flex flex-col gap-1.5 sm:col-span-2">
              <Label htmlFor="voice-url">{t("settings.voice.baseUrl")}</Label>
              <Input
                id="voice-url"
                type="url"
                value={baseUrl}
                onChange={(e) => setBaseUrl(e.target.value)}
              />
            </div>
          )}
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="voice-stt">{t("settings.voice.transcribeModel")}</Label>
            <Input
              id="voice-stt"
              value={transcribe}
              onChange={(e) => setTranscribe(e.target.value)}
              className="font-mono"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="voice-tts">{t("settings.voice.speakModel")}</Label>
            <Input
              id="voice-tts"
              value={speak}
              onChange={(e) => setSpeak(e.target.value)}
              className="font-mono"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="voice-voice">{t("settings.voice.voice")}</Label>
            <Input id="voice-voice" value={voice} onChange={(e) => setVoice(e.target.value)} />
          </div>
          {provider === CUSTOM && (
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="voice-key">{t("settings.voice.key")}</Label>
              <Input
                id="voice-key"
                type="password"
                autoComplete="off"
                value={key}
                placeholder={
                  saved.key_saved ? t("settings.voice.keySaved") : t("settings.voice.keyOptional")
                }
                onChange={(e) => setKey(e.target.value)}
              />
            </div>
          )}
        </div>
      )}
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {t("settings.rules.save")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.widgets.saved")} />
      </div>
      <Problem error={save.error} />
    </form>
  );
}

export function Voice() {
  const { read } = useSetting<SpeechSettings>("/api/speech");
  if (!read.data) return <Reading text={t("common.loading")} />;
  return <VoiceForm saved={read.data} />;
}

function WidgetsForm({ saved }: { saved: WidgetSettings }) {
  const { save } = useSetting<WidgetSettings, SaveWidgetSettings>("/api/settings/widgets");
  const [weather, setWeather] = useState(saved.weather);
  const [key, setKey] = useState("");
  const send = (remove: boolean) =>
    save.mutate(
      { weather, stock_api_key: remove ? "" : key.trim() || null },
      { onSuccess: () => setKey("") },
    );
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        send(false);
      }}
    >
      <p className="text-sm text-ink-muted">{t("settings.widgets.description")}</p>
      <div className="flex items-start gap-2">
        <Switch id="widget-weather" checked={weather} onCheckedChange={setWeather} />
        <Label htmlFor="widget-weather" className="flex flex-col items-start gap-0.5">
          {t("settings.widgets.weather")}
          <span className="text-xs font-normal text-ink-muted">
            {t("settings.widgets.weatherHint")}
          </span>
        </Label>
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="widget-stock">{t("settings.widgets.stockKey")}</Label>
        <Input
          id="widget-stock"
          type="password"
          autoComplete="off"
          value={key}
          onChange={(e) => setKey(e.target.value)}
          className="max-w-sm font-mono"
        />
        <span className="text-xs text-ink-faint">
          {saved.stock_key_hint
            ? t("settings.widgets.stockKeySaved", { end: saved.stock_key_hint })
            : t("settings.widgets.stockKeyHint")}
        </span>
      </div>
      <div className="flex items-center gap-2">
        <Button type="submit" disabled={save.isPending}>
          {t("settings.rules.save")}
        </Button>
        {saved.stock_key_hint && (
          <Button
            type="button"
            variant="ghost"
            disabled={save.isPending}
            onClick={() => send(true)}
          >
            {t("settings.widgets.removeKey")}
          </Button>
        )}
        <Saved show={save.isSuccess} text={t("settings.widgets.saved")} />
      </div>
      <Problem error={save.error} />
    </form>
  );
}

export function Widgets() {
  const { read } = useSetting<WidgetSettings>("/api/settings/widgets");
  if (!read.data) return <Reading text={t("common.loading")} />;
  return <WidgetsForm key={read.data.stock_key_hint ?? "none"} saved={read.data} />;
}
