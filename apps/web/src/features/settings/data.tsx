import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, RefreshCw, Trash2 } from "lucide-react";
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
} from "@/components/ui/alert-dialog";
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
import { hostKeys, useHost } from "@/host";
import { dateTime, number, relative, t, tn } from "@/i18n";
import { saveBlob } from "@/lib/save";
import { cn } from "@/lib/utils";
import { usePlatform } from "@/platform";
import type {
  BackupEntry,
  BackupInfo,
  BackupSchedule,
  BackupState,
  ExportResult,
  ExportState,
  OpenBackup,
  S3Settings,
  ServerInfo,
} from "@/protocol";
import { Block, Problem, Reading, Saved } from "./parts";

const backupKey = hostKeys.detail("settings", "backup");

/** A file's size in kilobytes or megabytes, to one place. */
export function sizeText(bytes: number): string {
  const kb = bytes / 1024;
  return kb < 1024
    ? t("settings.backup.kilobytes", { value: number(Math.max(kb, 0.1), 1) })
    : t("settings.backup.megabytes", { value: number(kb / 1024, 1) });
}

function useBackup() {
  const host = useHost();
  const queries = useQueryClient();
  const put = (next: BackupState) => queries.setQueryData(backupKey, next);
  const refresh = () => void queries.invalidateQueries({ queryKey: backupKey });
  return {
    state: useQuery({
      queryKey: backupKey,
      queryFn: () => host.get<BackupState>("/api/settings/backup"),
      refetchInterval: (q) => (q.state.data?.running ? 2000 : false),
    }),
    settings: useMutation({
      mutationFn: (body: {
        folder: string | null;
        schedule: BackupSchedule;
        keep: number;
        passphrase: string | null;
      }) => host.put<BackupState>("/api/settings/backup/settings", body),
      onSuccess: put,
    }),
    s3: useMutation({
      mutationFn: (body: unknown) => host.put<BackupState>("/api/settings/backup/s3", body),
      onSuccess: put,
    }),
    s3Test: useMutation({
      mutationFn: () => host.post<BackupEntry[]>("/api/settings/backup/s3/test", {}),
    }),
    run: useMutation({
      mutationFn: (passphrase: string | null) =>
        host.post<BackupEntry>("/api/settings/backup/run", { passphrase }),
      onSuccess: refresh,
    }),
    restore: useMutation({
      mutationFn: (body: OpenBackup) => host.post<BackupInfo>("/api/settings/backup/restore", body),
      onSuccess: refresh,
    }),
    cancel: useMutation({
      mutationFn: () => host.delete("/api/settings/backup/restore"),
      onSuccess: refresh,
    }),
  };
}

function WhereCard({ state }: { state: BackupState }) {
  const { settings } = useBackup();
  const platform = usePlatform();
  const [folder, setFolder] = useState(state.settings.folder ?? "");
  const [schedule, setSchedule] = useState<BackupSchedule>(state.settings.schedule);
  const [keep, setKeep] = useState(String(state.settings.keep));
  const [passphrase, setPassphrase] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const send = (pass: string | null) => {
    const n = Number(keep);
    if (!Number.isInteger(n) || n < 1) return setProblem(t("settings.checkpoints.whole"));
    setProblem(null);
    settings.mutate(
      { folder: folder.trim() || null, schedule, keep: n, passphrase: pass },
      { onSuccess: () => setPassphrase("") },
    );
  };
  return (
    <Block title={t("settings.backup.whereTitle")} about={t("settings.backup.whereHint")}>
      <form
        className="flex flex-col gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          send(passphrase ? passphrase : null);
        }}
      >
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="backup-folder">{t("settings.backup.folder")}</Label>
          <div className="flex gap-2">
            <Input
              id="backup-folder"
              value={folder}
              onChange={(e) => setFolder(e.target.value)}
              className="max-w-md font-mono text-xs"
            />
            <Button
              type="button"
              variant="outline"
              aria-label={t("settings.backup.chooseFolder")}
              onClick={async () => {
                const picked = await platform.pickFolder();
                if (picked.available && picked.value) setFolder(picked.value);
              }}
            >
              {t("settings.backup.choose")}
            </Button>
          </div>
        </div>
        <div className="flex flex-wrap gap-3">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="backup-schedule">{t("settings.backup.schedule")}</Label>
            <Select value={schedule} onValueChange={(v) => setSchedule(v as BackupSchedule)}>
              <SelectTrigger id="backup-schedule" className="w-40">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="off">{t("settings.backup.scheduleOff")}</SelectItem>
                <SelectItem value="daily">{t("settings.backup.scheduleDaily")}</SelectItem>
                <SelectItem value="weekly">{t("settings.backup.scheduleWeekly")}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="backup-keep">{t("settings.backup.keep")}</Label>
            <Input
              id="backup-keep"
              inputMode="numeric"
              value={keep}
              onChange={(e) => setKeep(e.target.value)}
              className="w-24"
            />
          </div>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="backup-pass">{t("settings.backup.passphrase")}</Label>
          <Input
            id="backup-pass"
            type="password"
            autoComplete="new-password"
            value={passphrase}
            placeholder={
              state.settings.has_passphrase ? t("settings.backup.passphraseSaved") : undefined
            }
            onChange={(e) => setPassphrase(e.target.value)}
            className="max-w-sm"
          />
          <span className="text-xs text-ink-faint">{t("settings.backup.passphraseHint")}</span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button type="submit" disabled={settings.isPending}>
            {t("settings.backup.save")}
          </Button>
          {state.settings.has_passphrase && (
            <Button type="button" variant="ghost" onClick={() => send("")}>
              {t("settings.backup.forgetPassphrase")}
            </Button>
          )}
          <Saved show={settings.isSuccess} text={t("settings.backup.saved")} />
        </div>
        <Problem error={problem ?? settings.error} />
      </form>
    </Block>
  );
}

function S3Card({ s3 }: { s3: S3Settings }) {
  const { s3: save, s3Test } = useBackup();
  const [v, setV] = useState({
    enabled: s3.enabled,
    endpoint: s3.endpoint,
    region: s3.region,
    bucket: s3.bucket,
    prefix: s3.prefix,
    path_style: s3.path_style,
  });
  const [access, setAccess] = useState("");
  const [secret, setSecret] = useState("");
  const field = (key: "endpoint" | "region" | "bucket" | "prefix", label: string) => (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={`s3-${key}`}>{label}</Label>
      <Input
        id={`s3-${key}`}
        value={v[key]}
        onChange={(e) => setV({ ...v, [key]: e.target.value })}
      />
    </div>
  );
  return (
    <Block title={t("settings.backup.s3Title")} about={t("settings.backup.s3Hint")}>
      <div className="flex items-center gap-2">
        <Switch
          id="s3-on"
          checked={v.enabled}
          onCheckedChange={(on) => setV({ ...v, enabled: on })}
        />
        <Label htmlFor="s3-on" className="font-normal">
          {t("settings.backup.s3Use")}
        </Label>
      </div>
      {v.enabled && (
        <>
          <div className="grid gap-3 sm:grid-cols-2">
            {field("endpoint", t("settings.backup.s3Endpoint"))}
            {field("bucket", t("settings.backup.s3Bucket"))}
            {field("region", t("settings.backup.s3Region"))}
            {field("prefix", t("settings.backup.s3Prefix"))}
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="s3-access">{t("settings.backup.s3AccessKey")}</Label>
              <Input
                id="s3-access"
                type="password"
                autoComplete="off"
                value={access}
                placeholder={s3.has_keys ? t("settings.backup.s3KeySaved") : undefined}
                onChange={(e) => setAccess(e.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="s3-secret">{t("settings.backup.s3SecretKey")}</Label>
              <Input
                id="s3-secret"
                type="password"
                autoComplete="off"
                value={secret}
                placeholder={s3.has_keys ? t("settings.backup.s3KeySaved") : undefined}
                onChange={(e) => setSecret(e.target.value)}
              />
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Checkbox
              id="s3-path"
              checked={v.path_style}
              onCheckedChange={(on) => setV({ ...v, path_style: on === true })}
            />
            <Label htmlFor="s3-path" className="font-normal">
              {t("settings.backup.s3PathStyle")}
            </Label>
          </div>
        </>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          disabled={save.isPending}
          onClick={() =>
            save.mutate(
              { ...v, access_key: access.trim() || null, secret_key: secret.trim() || null },
              { onSuccess: () => (setAccess(""), setSecret("")) },
            )
          }
        >
          {t("settings.backup.save")}
        </Button>
        {v.enabled && (
          <Button variant="outline" disabled={s3Test.isPending} onClick={() => s3Test.mutate()}>
            {t("settings.backup.s3Check")}
          </Button>
        )}
        <Saved show={save.isSuccess} text={t("settings.backup.saved")} />
        {s3Test.data && (
          <span role="status" className="text-sm text-done">
            {tn("settings.backup.s3Works", s3Test.data.length)}
          </span>
        )}
      </div>
      <Problem error={save.error ?? s3Test.error} />
    </Block>
  );
}

function Files({
  title,
  empty,
  files,
  onRestore,
  error,
}: {
  title: string;
  empty: string;
  files: BackupEntry[];
  onRestore: (path: string) => void;
  error?: string | null;
}) {
  return (
    <Block title={title}>
      {error && <p className="text-sm text-fault">{error}</p>}
      {files.length === 0 ? (
        <p className="text-sm text-ink-muted">{empty}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
          {files.map((f) => (
            <li key={f.path} className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
              <span className="flex-1 truncate font-mono text-xs">{f.name}</span>
              <span className="text-xs text-ink-muted">
                {t("settings.backup.fileMeta", {
                  date: dateTime(Number(f.modified)),
                  size: sizeText(Number(f.size)),
                })}
              </span>
              <Button size="sm" variant="outline" onClick={() => onRestore(f.path)}>
                {t("settings.backup.restore")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </Block>
  );
}

function Backup() {
  const { state, run, restore, cancel } = useBackup();
  const [once, setOnce] = useState("");
  const [asking, setAsking] = useState<{ path: string; remote: boolean } | null>(null);
  const [passphrase, setPassphrase] = useState("");
  const [other, setOther] = useState("");
  const data = state.data;
  if (!data) return <Reading text={t("settings.backup.loading")} />;
  const hasPlace = data.settings.folder !== null || data.settings.s3.enabled;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.backup.intro")}</p>
      {data.pending && (
        <section
          role="note"
          className="flex flex-col gap-2 rounded-lg border border-decide/40 bg-decide-wash p-4"
        >
          <h3 className="font-medium">{t("settings.backup.pendingTitle")}</h3>
          <p className="text-sm">
            {t("settings.backup.pendingText", { date: dateTime(Number(data.pending.created_at)) })}
          </p>
          <Button
            size="sm"
            variant="outline"
            className="self-start"
            disabled={cancel.isPending}
            onClick={() => cancel.mutate()}
          >
            {t("settings.backup.cancelRestore")}
          </Button>
        </section>
      )}
      <WhereCard key={JSON.stringify(data.settings)} state={data} />
      <S3Card key={JSON.stringify(data.settings.s3)} s3={data.settings.s3} />
      <Block title={t("settings.backup.nowTitle")}>
        <p className={cn("text-sm", data.last_error ? "text-fault" : "text-ink-muted")}>
          {data.last_error
            ? t("settings.backup.lastError", { error: data.last_error })
            : data.last_at !== null
              ? t("settings.backup.lastAt", { value: relative(Number(data.last_at)) })
              : t("settings.backup.never")}
        </p>
        {!hasPlace ? (
          <p className="text-sm text-ink-muted">{t("settings.backup.needFolder")}</p>
        ) : (
          <div className="flex flex-wrap items-end gap-2">
            {!data.settings.has_passphrase && (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="backup-once">{t("settings.backup.oncePassphrase")}</Label>
                <Input
                  id="backup-once"
                  type="password"
                  autoComplete="off"
                  value={once}
                  onChange={(e) => setOnce(e.target.value)}
                  className="w-56"
                />
              </div>
            )}
            <Button
              disabled={data.running || run.isPending || (!data.settings.has_passphrase && !once)}
              onClick={() => run.mutate(once || null, { onSuccess: () => setOnce("") })}
            >
              {data.running || run.isPending
                ? t("settings.backup.running")
                : t("settings.backup.backUpNow")}
            </Button>
          </div>
        )}
        <Problem error={run.error} />
      </Block>
      <Files
        title={t("settings.backup.filesTitle")}
        empty={t("settings.backup.noFiles")}
        files={data.files}
        onRestore={(path) => setAsking({ path, remote: false })}
      />
      {data.settings.s3.enabled && (
        <Files
          title={t("settings.backup.remoteTitle")}
          empty={t("settings.backup.noRemote")}
          files={data.remote}
          error={data.remote_error}
          onRestore={(path) => setAsking({ path, remote: true })}
        />
      )}
      <Block title={t("settings.backup.otherFile")}>
        <div className="flex gap-2">
          <Input
            aria-label={t("settings.backup.otherFile")}
            value={other}
            onChange={(e) => setOther(e.target.value)}
            className="max-w-md font-mono text-xs"
          />
          <Button
            variant="outline"
            disabled={!other.trim()}
            onClick={() => setAsking({ path: other.trim(), remote: false })}
          >
            {t("settings.backup.restore")}
          </Button>
        </div>
      </Block>
      <AlertDialog
        open={asking !== null}
        onOpenChange={(o) => !o && (setAsking(null), setPassphrase(""))}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("settings.backup.restoreTitle")}</AlertDialogTitle>
            <AlertDialogDescription>{t("settings.backup.restoreWarning")}</AlertDialogDescription>
          </AlertDialogHeader>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="restore-pass">{t("settings.backup.passphrase")}</Label>
            <Input
              id="restore-pass"
              type="password"
              autoComplete="off"
              value={passphrase}
              onChange={(e) => setPassphrase(e.target.value)}
            />
          </div>
          <Problem error={restore.error} />
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={!passphrase || restore.isPending}
              onClick={(e) => {
                e.preventDefault();
                if (asking)
                  restore.mutate(
                    { path: asking.path, passphrase, confirm: true, remote: asking.remote },
                    { onSuccess: () => (setAsking(null), setPassphrase("")) },
                  );
              }}
            >
              {t("settings.backup.restoreConfirm")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function Export() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.detail("settings", "export");
  const state = useQuery({
    queryKey: key,
    queryFn: () => host.get<ExportState>("/api/settings/export"),
  });
  const run = useMutation({
    mutationFn: () => host.post<ExportResult>("/api/settings/export", {}),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const remove = useMutation({
    mutationFn: (name: string) => host.delete(`/api/settings/export/${encodeURIComponent(name)}`),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const download = async (name: string) =>
    saveBlob(await host.download(`/api/settings/export/${encodeURIComponent(name)}`), name);
  return (
    <Block title={t("settings.export.title")} about={t("settings.export.hint")}>
      <div className="flex flex-wrap items-center gap-3">
        <Button disabled={run.isPending} onClick={() => run.mutate()}>
          {run.isPending ? t("settings.export.running") : t("settings.export.run")}
        </Button>
        {run.data && (
          <span role="status" className="text-sm text-done">
            {tn("settings.export.made", run.data.counts.chats)}{" "}
            {run.data.counts.secrets_redacted > 0 &&
              tn("settings.export.redacted", run.data.counts.secrets_redacted)}
          </span>
        )}
      </div>
      {(state.data?.files ?? []).length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.export.none")}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
          {(state.data?.files ?? []).map((f) => (
            <li key={f.name} className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
              <span className="flex-1 truncate font-mono text-xs">{f.name}</span>
              <span className="text-xs text-ink-muted">
                {t("settings.export.fileInfo", {
                  size: sizeText(f.size),
                  when: relative(f.created_at),
                })}
              </span>
              <Button
                size="sm"
                variant="outline"
                className="gap-1.5"
                onClick={() => void download(f.name)}
              >
                <Download aria-hidden />
                {t("settings.export.download")}
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("settings.export.delete", { name: f.name })}
                onClick={() => remove.mutate(f.name)}
              >
                <Trash2 />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <Problem error={run.error ?? remove.error} />
    </Block>
  );
}

export function BackupExport() {
  return (
    <div className="flex flex-col gap-6">
      <Backup />
      <Export />
    </div>
  );
}

/** One line of the host's log. */
export type LogEntry = {
  ts: string;
  level: string;
  target: string;
  message: string;
  fields: Record<string, unknown>;
};
export type LogPage = { entries: LogEntry[]; modules: string[]; dir: string; truncated: boolean };

export const LEVELS = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"] as const;
const ALL = "__all__";

/** The log address with its filters. */
export function logPath(level: string, module: string, q: string): string {
  let path = "/api/logs?limit=300";
  for (const [k, v] of [
    ["level", level],
    ["module", module],
    ["q", q],
  ] as const)
    if (v) path += `&${k}=${encodeURIComponent(v)}`;
  return path;
}

const levelTone: Record<string, string> = {
  ERROR: "text-fault",
  WARN: "text-decide",
  INFO: "text-ink",
  DEBUG: "text-ink-muted",
  TRACE: "text-ink-faint",
};

export function Diagnostics() {
  const host = useHost();
  const [filters, setFilters] = useState({ level: "", module: "", q: "" });
  const [draft, setDraft] = useState(filters);
  const info = useQuery({
    queryKey: hostKeys.list("server"),
    queryFn: () => host.get<ServerInfo>("/api/server"),
  });
  const logs = useQuery({
    queryKey: hostKeys.list("logs", filters),
    queryFn: () => host.get<LogPage>(logPath(filters.level, filters.module, filters.q)),
  });
  return (
    <div className="flex flex-col gap-5">
      <dl
        aria-label={t("settings.serverSection.serverDetails")}
        className="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 rounded-lg border border-line p-4 text-sm"
      >
        <dt className="text-ink-muted">{t("settings.serverSection.address")}</dt>
        <dd className="font-mono text-xs">{host.base}</dd>
        <dt className="text-ink-muted">{t("settings.serverSection.version")}</dt>
        <dd className="font-mono text-xs">
          {info.data?.version ?? t("settings.serverSection.unknown")}
        </dd>
        <dt className="text-ink-muted">{t("settings.serverSection.dataFolder")}</dt>
        <dd className="font-mono text-xs break-all">
          {info.data?.data_dir ?? t("settings.serverSection.unknown")}
        </dd>
      </dl>
      <section aria-labelledby="diagnostics-logs" className="flex flex-col gap-3">
        <h3 id="diagnostics-logs" className="font-medium">
          {t("settings.diagnostics.logs")}
        </h3>
        <p className="text-sm text-ink-muted">{t("settings.diagnostics.description")}</p>
        <form
          className="flex flex-wrap items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            setFilters(draft);
          }}
        >
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="log-level">{t("settings.diagnostics.level")}</Label>
            <Select
              value={draft.level || ALL}
              onValueChange={(v) => setDraft({ ...draft, level: v === ALL ? "" : v })}
            >
              <SelectTrigger id="log-level" className="w-40">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={ALL}>{t("settings.diagnostics.allLevels")}</SelectItem>
                {LEVELS.map((l) => (
                  <SelectItem key={l} value={l}>
                    {t("settings.diagnostics.atLeast", { level: l })}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="log-module">{t("settings.diagnostics.module")}</Label>
            <Input
              id="log-module"
              list="log-modules"
              placeholder={t("settings.diagnostics.allModules")}
              value={draft.module}
              onChange={(e) => setDraft({ ...draft, module: e.target.value })}
              className="w-48"
            />
            <datalist id="log-modules">
              {(logs.data?.modules ?? []).map((m) => (
                <option key={m} value={m} aria-label={m} />
              ))}
            </datalist>
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="log-q">{t("settings.diagnostics.search")}</Label>
            <Input
              id="log-q"
              value={draft.q}
              onChange={(e) => setDraft({ ...draft, q: e.target.value })}
              className="w-56"
            />
          </div>
          <Button type="submit">{t("settings.diagnostics.apply")}</Button>
          <Button
            type="button"
            variant="ghost"
            className="gap-1.5"
            onClick={() => void logs.refetch()}
          >
            <RefreshCw aria-hidden />
            {t("settings.diagnostics.refresh")}
          </Button>
        </form>
        {logs.data && (
          <p className="text-xs text-ink-faint">
            {t("settings.diagnostics.folder", { dir: logs.data.dir })}
          </p>
        )}
        {!logs.data ? (
          <Reading text={t("common.loading")} />
        ) : logs.data.entries.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("settings.diagnostics.empty")}</p>
        ) : (
          <ol
            aria-label={t("settings.diagnostics.logs")}
            className="max-h-[32rem] overflow-auto rounded-md bg-surface-sunken p-3 font-mono text-xs"
          >
            {logs.data.entries.map((e, i) => (
              // oxlint-disable-next-line no-array-index-key -- log lines can repeat exactly
              <li key={`${i}-${e.ts}`} className="flex gap-2 whitespace-pre-wrap">
                <span className="shrink-0 text-ink-faint">{e.ts}</span>
                <span className={cn("w-12 shrink-0", levelTone[e.level])}>{e.level}</span>
                <span className="shrink-0 text-ink-muted">{e.target}</span>
                <span className="min-w-0">{e.message}</span>
              </li>
            ))}
          </ol>
        )}
        {logs.data?.truncated && (
          <p className="text-xs text-ink-faint">{t("settings.diagnostics.more")}</p>
        )}
        <Problem error={logs.error} />
      </section>
    </div>
  );
}
