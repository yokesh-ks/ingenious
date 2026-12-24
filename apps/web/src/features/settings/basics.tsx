import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bell, BellOff, Moon, Sun } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Kbd } from "@/components/ui/kbd";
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
import { LANGUAGES, t } from "@/i18n";
import { useLanguage } from "@/i18n/use-language";
import { useTheme } from "@/lib/theme";
import { cn } from "@/lib/utils";
import type {
  ConnectGitLabRequest,
  GitHubConnection,
  GitLabConnection,
  ServerInfo,
  UpdateCheck,
} from "@/protocol";
import { setShellPrefs, useShellPrefs } from "@/shell/prefs";
import { Block, Problem, Reading, WithCode } from "./parts";

export function Appearance() {
  const { theme, setTheme } = useTheme();
  const { language, setLanguage } = useLanguage();
  const options = [
    ["light", t("settings.theme.light"), Sun],
    ["dark", t("settings.theme.dark"), Moon],
  ] as const;
  return (
    <div className="flex flex-col gap-6">
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-2 text-sm font-medium">
          {t("settings.appearanceSection.theme")}
        </legend>
        <div className="grid max-w-md grid-cols-2 gap-3">
          {options.map(([value, label, Icon]) => (
            <label
              key={value}
              className={cn(
                "flex cursor-pointer flex-col items-center gap-2 rounded-xl border px-2 py-5 text-sm has-focus-visible:ring-2 has-focus-visible:ring-cobalt",
                theme === value
                  ? "border-ink/40 bg-surface-sunken"
                  : "border-line hover:bg-surface-sunken/50",
              )}
            >
              <input
                type="radio"
                name="theme"
                value={value}
                checked={theme === value}
                onChange={() => setTheme(value)}
                className="sr-only"
              />
              <Icon aria-hidden className="size-5" />
              {label}
            </label>
          ))}
        </div>
      </fieldset>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="settings-language">{t("settings.appearanceSection.language")}</Label>
        <Select value={language} onValueChange={(id) => void setLanguage(id)}>
          <SelectTrigger id="settings-language" className="w-60">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {LANGUAGES.map((l) => (
              <SelectItem key={l.id} value={l.id}>
                {l.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
    </div>
  );
}

export function Notifications() {
  const { notifications } = useShellPrefs();
  const Icon = notifications ? Bell : BellOff;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">
        {t("settings.notificationsSection.whenYouAreAwayFrom")}
      </p>
      <div className="flex items-center gap-3 rounded-lg border border-line p-4">
        <Icon aria-hidden className={cn("size-5", notifications ? "text-ink" : "text-ink-muted")} />
        <div className="flex flex-1 flex-col">
          <span className="text-sm font-medium">
            {t("settings.notificationsSection.approvalNotifications")}
          </span>
          <span className="text-xs text-ink-muted">
            {notifications
              ? t("settings.notificationsSection.onNotifiesYouWhenApproval")
              : t("settings.notificationsSection.offNoNotificationsWillBe")}
          </span>
        </div>
        <Switch
          checked={notifications}
          aria-label={
            notifications
              ? t("settings.notificationsSection.disableNotifications")
              : t("settings.notificationsSection.enableNotifications")
          }
          onCheckedChange={(on) => setShellPrefs({ notifications: on })}
        />
      </div>
    </div>
  );
}

const apple = typeof navigator !== "undefined" && navigator.platform.startsWith("Mac");
const mod = apple ? "⌘" : "Ctrl";

/** The app's keyboard shortcuts, with this machine's modifier keys. */
export const SHORTCUTS: Array<[() => string, string[]]> = [
  [() => t("settings.shortcut.openTheCommandPalette"), [mod, "K"]],
  [() => t("settings.shortcut.toggleSidebar"), [mod, "B"]],
  [() => t("settings.shortcut.toggleFocusMode"), [mod, "⇧", "F"]],
  [() => t("settings.shortcut.toggleWorkspacePanel"), [mod, "⇧", "B"]],
  [() => t("settings.shortcut.openWorkspaceFiles"), [mod, apple ? "⌥" : "Alt", "P"]],
  [() => t("settings.shortcut.openANewTerminal"), [mod, "`"]],
  [() => t("settings.shortcut.splitThePane"), [mod, "\\"]],
  [() => t("settings.shortcut.closeTheTab"), [mod, apple ? "⌥" : "Alt", "W"]],
  [() => t("settings.shortcut.renameTheSession"), [mod, apple ? "⌥" : "Alt", "G"]],
  [() => t("settings.shortcut.forkTheSession"), [mod, "⇧", "S"]],
  [() => t("settings.shortcut.archiveTheSession"), [mod, apple ? "⌥" : "Alt", "A"]],
];

export function Shortcuts() {
  return (
    <section aria-label={t("settings.shortcutsSection.keyboardShortcuts")}>
      <ul className="flex flex-col divide-y divide-line rounded-lg border border-line">
        {SHORTCUTS.map(([label, keys]) => (
          <li key={label()} className="flex items-center gap-3 px-4 py-2.5 text-sm">
            <span className="flex-1">{label()}</span>
            <span className="flex gap-1">
              {keys.map((k) => (
                <Kbd key={k}>{k}</Kbd>
              ))}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

export function Server() {
  const host = useHost();
  const info = useQuery({
    queryKey: hostKeys.list("server"),
    queryFn: () => host.get<ServerInfo>("/api/server"),
  });
  const updates = useQuery({
    queryKey: hostKeys.list("updates"),
    queryFn: () => host.get<UpdateCheck>("/api/updates"),
  });
  const unknown = t("settings.serverSection.unknown");
  const rows: Array<[string, string]> = [
    [t("settings.serverSection.address"), host.base],
    [
      t("settings.serverSection.version"),
      info.data?.version ?? (info.isPending ? t("common.loading") : unknown),
    ],
    [
      t("settings.serverSection.dataFolder"),
      info.data?.data_dir ?? (info.isPending ? t("common.loading") : unknown),
    ],
  ];
  return (
    <dl
      aria-label={t("settings.serverSection.serverDetails")}
      className="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 rounded-lg border border-line p-4 text-sm"
    >
      {rows.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-ink-muted">{k}</dt>
          <dd className="font-mono text-xs break-all">{v}</dd>
        </div>
      ))}
      <dt className="text-ink-muted">{t("settings.serverSection.updates")}</dt>
      <dd>
        {updates.data?.newer && updates.data.url ? (
          <a
            href={updates.data.url}
            target="_blank"
            rel="noreferrer"
            className="text-cobalt underline-offset-2 hover:underline"
          >
            {t("updates.download")} {updates.data.latest}
          </a>
        ) : (
          <span className="text-ink-muted">
            {updates.data?.current ?? (updates.isPending ? t("common.loading") : unknown)}
          </span>
        )}
      </dd>
    </dl>
  );
}

function useConnection<T>(path: string) {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.detail("settings", path);
  const read = useQuery({ queryKey: key, queryFn: () => host.get<T>(path) });
  const connect = useMutation({
    mutationFn: (body: unknown) => host.put<T>(path, body),
    onSuccess: (next) => queries.setQueryData(key, next),
  });
  const disconnect = useMutation({
    mutationFn: () => host.delete(path),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  return { read, connect, disconnect };
}

export function GitHub() {
  const { read, connect, disconnect } = useConnection<GitHubConnection>("/api/settings/github");
  const [token, setToken] = useState("");
  const found = read.data;
  if (!found) return <Reading text={t("common.loading")} />;
  return (
    <Block label={t("settings.gitHubSection.githubConnection")}>
      {found.connected ? (
        <div className="flex flex-wrap items-center gap-3">
          <p className="flex-1 text-sm">
            {found.login
              ? t("settings.gitHubSection.connectedAs", { login: found.login })
              : t("settings.gitHubSection.connectedToYourAccount")}
          </p>
          <Button
            variant="outline"
            disabled={disconnect.isPending}
            onClick={() => disconnect.mutate()}
          >
            {t("settings.gitHubSection.disconnect")}
          </Button>
        </div>
      ) : (
        <form
          className="flex flex-col gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            connect.mutate({ token: token.trim() }, { onSuccess: () => setToken("") });
          }}
        >
          <p className="text-sm text-ink-muted">
            <WithCode text={t("settings.gitHubSection.pasteAToken")} />
          </p>
          <div className="flex gap-2">
            <Input
              type="password"
              autoComplete="off"
              aria-label={t("settings.gitHubSection.githubToken")}
              value={token}
              onChange={(e) => setToken(e.target.value)}
              className="max-w-sm font-mono"
            />
            <Button type="submit" disabled={!token.trim() || connect.isPending}>
              {t("settings.gitHubSection.connectGithub")}
            </Button>
          </div>
        </form>
      )}
      <Problem error={connect.error ?? disconnect.error} />
    </Block>
  );
}

export function GitLab() {
  const { read, connect, disconnect } = useConnection<GitLabConnection>("/api/settings/gitlab");
  const [token, setToken] = useState("");
  const [url, setUrl] = useState("");
  const found = read.data;
  if (!found) return <Reading text={t("common.loading")} />;
  return (
    <Block label={t("settings.gitLabSection.connection")}>
      {found.connected ? (
        <div className="flex flex-wrap items-center gap-3">
          <p className="flex-1 text-sm">
            {found.username
              ? t("settings.gitLabSection.connectedAs", {
                  url: found.url,
                  username: found.username,
                })
              : t("settings.gitLabSection.connected", { url: found.url })}
          </p>
          <Button
            variant="outline"
            disabled={disconnect.isPending}
            onClick={() => disconnect.mutate()}
          >
            {t("settings.gitLabSection.disconnect")}
          </Button>
        </div>
      ) : (
        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            connect.mutate(
              { token: token.trim(), url: url.trim() || null } satisfies ConnectGitLabRequest,
              { onSuccess: () => setToken("") },
            );
          }}
        >
          <p className="text-sm text-ink-muted">
            <WithCode text={t("settings.gitLabSection.pasteAToken")} />
          </p>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="gitlab-url">{t("settings.gitLabSection.address")}</Label>
            <Input
              id="gitlab-url"
              type="url"
              placeholder={t("web.settings.gitlabExample")}
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              className="max-w-sm"
            />
          </div>
          <div className="flex gap-2">
            <Input
              type="password"
              autoComplete="off"
              aria-label={t("settings.gitLabSection.token")}
              value={token}
              onChange={(e) => setToken(e.target.value)}
              className="max-w-sm font-mono"
            />
            <Button type="submit" disabled={!token.trim() || connect.isPending}>
              {t("settings.gitLabSection.connect")}
            </Button>
          </div>
        </form>
      )}
      <Problem error={connect.error ?? disconnect.error} />
    </Block>
  );
}
