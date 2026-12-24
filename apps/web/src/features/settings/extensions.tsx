import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Pencil, Plus, Trash2 } from "lucide-react";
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
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { hostKeys, useHost } from "@/host";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import type {
  ExtensionState,
  ExtensionToolInfo,
  InstalledPackage,
  McpServer,
  PackageList,
  PluginCatalogue,
  PluginList,
  ReloadedExtensions,
  SaveMcpServerRequest,
} from "@/protocol";
import { Block, lines, Problem, Reading, WithCode } from "./parts";

const enc = encodeURIComponent;
const mcpKey = hostKeys.list("mcp-servers");
const pluginsKey = hostKeys.list("plugins-installed");

function StateBadge({ state, ready }: { state: ExtensionState; ready: string }) {
  const [label, tone] =
    state === "ready"
      ? [ready, "bg-done-wash text-done"]
      : state === "failed"
        ? [t("settings.extensionState.failed"), "bg-fault-wash text-fault"]
        : [t("settings.extensionState.starting"), "bg-cobalt-wash text-cobalt"];
  return <span className={cn("rounded px-1.5 py-0.5 text-xs font-medium", tone)}>{label}</span>;
}

function Tools({ tools, label }: { tools: ExtensionToolInfo[]; label: string }) {
  if (tools.length === 0) return null;
  return (
    <ul aria-label={label} className="flex flex-wrap gap-1">
      {tools.map((tool) => (
        <li key={tool.offered_as}>
          <Badge variant="outline" title={tool.description} className="font-mono">
            {tool.offered_as}
          </Badge>
        </li>
      ))}
    </ul>
  );
}

function useReload() {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.post<ReloadedExtensions>("/api/settings/extensions/reload", {}),
    onSuccess: (next) => {
      queries.setQueryData(mcpKey, next.mcp_servers);
      queries.setQueryData(pluginsKey, next.plugins);
    },
  });
}

function ReloadButton() {
  const reload = useReload();
  return (
    <div className="flex flex-col gap-1">
      <Button
        size="sm"
        variant="outline"
        className="self-start"
        disabled={reload.isPending}
        onClick={() => reload.mutate()}
      >
        {reload.isPending
          ? t("settings.reloadExtensionsButton.reloading")
          : t("settings.reloadExtensionsButton.reloadServersAndPlugins")}
      </Button>
      <Problem error={reload.error} />
    </div>
  );
}

type SecretRow = { name: string; value: string; hint?: string };

/** What saving the MCP form sends: the transport and the sign-in names, with values only where typed. */
export function mcpRequest(
  name: string,
  local: boolean,
  command: string,
  args: string,
  url: string,
  secrets: SecretRow[],
): SaveMcpServerRequest {
  return {
    name: name.trim(),
    transport: local
      ? { type: "stdio", command: command.trim(), args: lines(args) }
      : { type: "http", url: url.trim() },
    secrets: secrets
      .filter((s) => s.name.trim())
      .map((s) => ({ name: s.name.trim(), value: s.value ? s.value : null })),
  };
}

function McpForm({ server, onDone }: { server: McpServer | null; onDone: () => void }) {
  const host = useHost();
  const queries = useQueryClient();
  const [name, setName] = useState(server?.name ?? "");
  const [local, setLocal] = useState(server ? server.transport.type === "stdio" : true);
  const [command, setCommand] = useState(
    server?.transport.type === "stdio" ? server.transport.command : "",
  );
  const [args, setArgs] = useState(
    server?.transport.type === "stdio" ? server.transport.args.join("\n") : "",
  );
  const [url, setUrl] = useState(server?.transport.type === "http" ? server.transport.url : "");
  const [secrets, setSecrets] = useState<SecretRow[]>(
    server?.secrets.map((s) => ({ name: s.name, value: "", hint: s.hint })) ?? [],
  );
  const save = useMutation({
    mutationFn: (body: SaveMcpServerRequest) =>
      server
        ? host.put<McpServer>(`/api/settings/mcp-servers/${enc(server.id)}`, body)
        : host.post<McpServer>("/api/settings/mcp-servers", body),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: mcpKey });
      onDone();
    },
  });
  const setRow = (i: number, patch: Partial<SecretRow>) =>
    setSecrets(secrets.map((s, j) => (j === i ? { ...s, ...patch } : s)));
  return (
    <form
      aria-label={
        server
          ? t("settings.mcpServersSection.change", { name: server.name })
          : t("settings.mcpServersSection.addAnMcpServer")
      }
      className="flex flex-col gap-3 rounded-lg border border-line p-4"
      onSubmit={(e) => {
        e.preventDefault();
        save.mutate(mcpRequest(name, local, command, args, url, secrets));
      }}
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="mcp-name">{t("common.name")}</Label>
        <Input
          id="mcp-name"
          required
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="max-w-sm"
        />
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">
          {t("settings.mcpServersSection.runsAs")}
        </legend>
        <RadioGroup
          value={local ? "local" : "remote"}
          onValueChange={(v) => setLocal(v === "local")}
        >
          <div className="flex items-center gap-2">
            <RadioGroupItem id="mcp-local" value="local" />
            <Label htmlFor="mcp-local" className="font-normal">
              {t("settings.mcpServersSection.aCommandOnThisComputer")}
            </Label>
          </div>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="mcp-remote" value="remote" />
            <Label htmlFor="mcp-remote" className="font-normal">
              {t("settings.mcpServersSection.aRemoteServerAtA")}
            </Label>
          </div>
        </RadioGroup>
      </fieldset>
      {local ? (
        <>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="mcp-command">{t("settings.mcpServersSection.command")}</Label>
            <Input
              id="mcp-command"
              required
              value={command}
              placeholder={t("settings.mcpServersSection.npx")}
              onChange={(e) => setCommand(e.target.value)}
              className="max-w-sm font-mono"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="mcp-args">{t("settings.mcpServersSection.argumentsOneALine")}</Label>
            <Textarea
              id="mcp-args"
              rows={3}
              value={args}
              onChange={(e) => setArgs(e.target.value)}
              className="font-mono text-xs"
            />
          </div>
        </>
      ) : (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="mcp-url">{t("settings.mcpServersSection.url")}</Label>
          <Input
            id="mcp-url"
            type="url"
            required
            value={url}
            placeholder={t("settings.mcpServersSection.httpsMcpExampleComMcp")}
            onChange={(e) => setUrl(e.target.value)}
            className="max-w-md"
          />
        </div>
      )}
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">
          {local
            ? t("settings.mcpServersSection.signInEnvironment")
            : t("settings.mcpServersSection.signInHeaders")}
        </legend>
        <p className="text-xs text-ink-faint">
          {local
            ? t("settings.mcpServersSection.forExampleApiTokenIf")
            : t("settings.mcpServersSection.forExampleAuthorizationWithThe")}
        </p>
        {secrets.map((row, i) => (
          // oxlint-disable-next-line no-array-index-key -- rows are edited in place and have no id yet
          <div key={i} className="flex flex-wrap items-center gap-2">
            <Input
              aria-label={t("settings.mcpServersSection.signInName")}
              value={row.name}
              placeholder={
                local
                  ? t("web.settings.mcpEnvExample")
                  : t("settings.mcpServersSection.authorization")
              }
              onChange={(e) => setRow(i, { name: e.target.value })}
              className="w-48 font-mono"
            />
            <Input
              type="password"
              autoComplete="off"
              aria-label={t("settings.mcpServersSection.valueOf", {
                value: row.name || t("settings.mcpServersSection.theSignIn"),
              })}
              value={row.value}
              placeholder={
                row.hint
                  ? t("settings.mcpServersSection.saved", { hint: row.hint })
                  : t("settings.mcpServersSection.value")
              }
              onChange={(e) => setRow(i, { value: e.target.value })}
              className="w-64 font-mono"
            />
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("common.remove")}
              onClick={() => setSecrets(secrets.filter((_, j) => j !== i))}
            >
              <Trash2 />
            </Button>
          </div>
        ))}
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className="gap-1.5 self-start"
          onClick={() => setSecrets([...secrets, { name: "", value: "" }])}
        >
          <Plus aria-hidden />
          {t("settings.mcpServersSection.addSignInValue")}
        </Button>
        <p className="text-xs text-ink-faint">
          {t("settings.mcpServersSection.storedEncryptedAndNeverShown")}
        </p>
      </fieldset>
      <div className="flex gap-2">
        <Button type="submit" disabled={save.isPending}>
          {server
            ? t("settings.mcpServersSection.saveAndRestart")
            : t("settings.mcpServersSection.addServer")}
        </Button>
        <Button type="button" variant="ghost" onClick={onDone}>
          {t("common.cancel")}
        </Button>
      </div>
      <Problem error={save.error} />
    </form>
  );
}

export function McpServers() {
  const host = useHost();
  const queries = useQueryClient();
  const list = useQuery({
    queryKey: mcpKey,
    queryFn: () => host.get<McpServer[]>("/api/settings/mcp-servers"),
  });
  const remove = useMutation({
    mutationFn: (id: string) => host.delete(`/api/settings/mcp-servers/${enc(id)}`),
    onSuccess: () => void queries.invalidateQueries({ queryKey: mcpKey }),
  });
  const [editing, setEditing] = useState<McpServer | "new" | null>(null);
  const [removing, setRemoving] = useState<McpServer | null>(null);
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">
        {t("settings.mcpServersSection.anMcpServerGivesThe")}
      </p>
      <ReloadButton />
      {editing ? (
        <McpForm server={editing === "new" ? null : editing} onDone={() => setEditing(null)} />
      ) : (
        <Button className="gap-1.5 self-start" onClick={() => setEditing("new")}>
          <Plus aria-hidden />
          {t("settings.mcpServersSection.addMcpServer")}
        </Button>
      )}
      {!list.data ? (
        <Reading text={t("settings.mcpServersSection.loadingMcpServers")} />
      ) : list.data.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.mcpServersSection.noMcpServersYet")}</p>
      ) : (
        <ul aria-label={t("settings.mcpServersSection.mcpServers")} className="flex flex-col gap-2">
          {list.data.map((s) => (
            <li key={s.id} className="flex flex-col gap-2 rounded-lg border border-line p-4">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{s.name}</span>
                <StateBadge state={s.state} ready={t("settings.mcpServersSection.connected")} />
                <span className="font-mono text-xs text-ink-muted">
                  {s.transport.type === "stdio"
                    ? [s.transport.command, ...s.transport.args].join(" ")
                    : s.transport.url}
                </span>
                <span className="ml-auto flex gap-1">
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label={t("settings.mcpServersSection.change", { name: s.name })}
                    onClick={() => setEditing(s)}
                  >
                    <Pencil />
                  </Button>
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    className="text-fault"
                    aria-label={t("settings.mcpServersSection.removeTheServer", { name: s.name })}
                    onClick={() => setRemoving(s)}
                  >
                    <Trash2 />
                  </Button>
                </span>
              </div>
              {s.error && (
                <p className="text-sm text-fault">
                  {s.state === "ready"
                    ? t("settings.mcpServersSection.lastRestartFailed", { error: s.error })
                    : s.error}
                </p>
              )}
              <Tools
                tools={s.tools}
                label={t("settings.mcpServersSection.toolsOf", { name: s.name })}
              />
            </li>
          ))}
        </ul>
      )}
      <Problem error={remove.error} />
      <AlertDialog open={removing !== null} onOpenChange={(o) => !o && setRemoving(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {removing && t("settings.mcpServersSection.removeTheServer", { name: removing.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.mcpServersSection.itsToolsStopBeingOffered")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => removing && remove.mutate(removing.id)}
            >
              {t("common.remove")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function Catalogue() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.list("plugin-catalogue");
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<PluginCatalogue>("/api/plugins/catalogue"),
  });
  const [unsigned, setUnsigned] = useState(false);
  const install = useMutation({
    mutationFn: (id: string) =>
      host.post<PluginCatalogue>(`/api/plugins/catalogue/${enc(id)}/install`, {
        allow_unsigned: unsigned,
      }),
    onSuccess: (next) => {
      queries.setQueryData(key, next);
      void queries.invalidateQueries({ queryKey: hostKeys.list("packages") });
      void queries.invalidateQueries({ queryKey: pluginsKey });
    },
  });
  const data = list.data;
  return (
    <Block title={t("settings.pluginCatalogue.title")} about={t("settings.pluginCatalogue.about")}>
      {!data ? (
        <Reading text={t("settings.pluginCatalogue.loading")} />
      ) : !data.registry ? (
        <p className="text-sm text-ink-muted">{t("settings.pluginCatalogue.noRegistry")}</p>
      ) : (
        <>
          {data.problem && <p className="text-sm text-fault">{data.problem}</p>}
          <div className="flex items-center gap-2">
            <Checkbox
              id="catalogue-unsigned"
              checked={unsigned}
              onCheckedChange={(on) => setUnsigned(on === true)}
            />
            <Label htmlFor="catalogue-unsigned" className="font-normal">
              {t("settings.pluginCatalogue.allowUnsigned")}
            </Label>
          </div>
          {data.plugins.length === 0 ? (
            <p className="text-sm text-ink-muted">{t("settings.pluginCatalogue.empty")}</p>
          ) : (
            <ul className="flex flex-col gap-2">
              {data.plugins.map((p) => (
                <li key={p.id} className="flex flex-col gap-1 rounded-md border border-line p-3">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium">{p.name}</span>
                    <span className="text-xs text-ink-muted">
                      {t("settings.pluginCatalogue.version", { version: p.version })}
                    </span>
                    {!p.installed && (
                      <Button
                        size="sm"
                        variant="outline"
                        className="ml-auto"
                        disabled={install.isPending}
                        onClick={() => install.mutate(p.id)}
                      >
                        {install.isPending && install.variables === p.id
                          ? t("settings.pluginCatalogue.installing")
                          : t("settings.pluginCatalogue.install")}
                      </Button>
                    )}
                  </div>
                  <p className="text-sm text-ink-muted">{p.description}</p>
                  <p className="text-xs text-ink-faint">
                    {p.permissions.length === 0
                      ? t("settings.pluginCatalogue.noPermissions")
                      : t("settings.pluginCatalogue.asksFor", {
                          permissions: p.permissions.join(", "),
                        })}
                  </p>
                  <p className="text-xs">
                    {!p.installed
                      ? t("settings.pluginCatalogue.notInstalled")
                      : p.loaded
                        ? t("settings.pluginCatalogue.loaded")
                        : p.enabled
                          ? t("settings.pluginCatalogue.waiting")
                          : t("settings.pluginCatalogue.off")}
                  </p>
                </li>
              ))}
            </ul>
          )}
          <Problem error={install.error} />
        </>
      )}
    </Block>
  );
}

export function Plugins() {
  const host = useHost();
  const list = useQuery({
    queryKey: pluginsKey,
    queryFn: () => host.get<PluginList>("/api/settings/plugins"),
  });
  const data = list.data;
  return (
    <div className="flex flex-col gap-4">
      {data && (
        <p className="text-sm text-ink-muted">
          <WithCode
            text={t("settings.pluginsSection.intro", { folder: data.folder })
              .replaceAll("<folder>", "<code>")
              .replaceAll("</folder>", "</code>")}
          />
        </p>
      )}
      <ReloadButton />
      {!data ? (
        <Reading text={t("settings.pluginsSection.loadingPlugins")} />
      ) : data.plugins.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.pluginsSection.noPluginsYet")}</p>
      ) : (
        <ul aria-label={t("settings.pluginsSection.plugins")} className="flex flex-col gap-2">
          {data.plugins.map((p) => (
            <li key={p.id} className="flex flex-col gap-2 rounded-lg border border-line p-4">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{p.name}</span>
                <StateBadge state={p.state} ready={t("settings.pluginsSection.loaded")} />
              </div>
              <p className="text-sm text-ink-muted">{p.description}</p>
              {p.package && (
                <p className="text-xs text-ink-faint">
                  {t("settings.pluginsSection.package", { package: p.package })}
                </p>
              )}
              {p.hooks > 0 && (
                <p className="text-xs text-ink-faint">
                  {t("settings.pluginsSection.hooks", {
                    count: String(p.hooks),
                    permissions: p.permissions.length
                      ? p.permissions.join(", ")
                      : t("settings.pluginsSection.hooksNothing"),
                  })}
                </p>
              )}
              {p.error && (
                <p className="text-sm text-fault">
                  {p.state === "ready"
                    ? t("settings.pluginsSection.lastReloadFailed", { error: p.error })
                    : p.error}
                </p>
              )}
              <Tools
                tools={p.tools}
                label={t("settings.pluginsSection.toolsOf", { name: p.name })}
              />
              {p.providers.length > 0 && (
                <ul
                  aria-label={t("settings.pluginsSection.modelProvidersOf", { name: p.name })}
                  className="flex flex-wrap gap-1"
                >
                  {p.providers.map((pr) => (
                    <li key={pr.id}>
                      <Badge variant="secondary">{pr.name}</Badge>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
      <Catalogue />
    </div>
  );
}

const PERMISSION: Record<string, () => string> = {
  browser: () => t("settings.extensions.permission.browser"),
  "fs.read": () => t("settings.extensions.permission.fsRead"),
  "fs.write": () => t("settings.extensions.permission.fsWrite"),
  git: () => t("settings.extensions.permission.git"),
  network: () => t("settings.extensions.permission.network"),
  notifications: () => t("settings.extensions.permission.notifications"),
  "remote-control": () => t("settings.extensions.permission.remoteControl"),
  secrets: () => t("settings.extensions.permission.secrets"),
  shell: () => t("settings.extensions.permission.shell"),
};
export const permissionText = (name: string) => PERMISSION[name]?.() ?? name;

export function Extensions() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.list("packages");
  const list = useQuery({ queryKey: key, queryFn: () => host.get<PackageList>("/api/packages") });
  const refresh = () => void queries.invalidateQueries({ queryKey: key });
  const grant = useMutation({
    mutationFn: ({
      id,
      permission,
      granted,
    }: {
      id: string;
      permission: string;
      granted: boolean | null;
    }) =>
      granted === null
        ? host.delete(`/api/packages/${enc(id)}/permissions/${enc(permission)}`)
        : host
            .post<InstalledPackage>(`/api/packages/${enc(id)}/permissions/${enc(permission)}`, {
              granted,
            })
            .then(() => undefined),
    onSuccess: refresh,
  });
  const enable = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      host.put<InstalledPackage>(`/api/packages/${enc(id)}/enabled`, { enabled }),
    onSuccess: refresh,
  });
  const uninstall = useMutation({
    mutationFn: (id: string) => host.delete(`/api/packages/${enc(id)}`),
    onSuccess: refresh,
  });
  const [removing, setRemoving] = useState<InstalledPackage | null>(null);
  if (!list.data) return <Reading text={t("settings.extensions.loading")} />;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.extensions.intro")}</p>
      {list.data.packages.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.extensions.none")}</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {list.data.packages.map((pkg) => {
            const waiting = pkg.permissions.some((p) => p.state === "asked");
            return (
              <li key={pkg.id} className="flex flex-col gap-2 rounded-lg border border-line p-4">
                <div className="flex flex-wrap items-center gap-2">
                  <Switch
                    checked={pkg.enabled}
                    aria-label={t("settings.extensions.switchAria", { name: pkg.name })}
                    onCheckedChange={(enabled) => enable.mutate({ id: pkg.id, enabled })}
                  />
                  <span className="font-medium">{pkg.name}</span>
                  <span className="text-xs text-ink-muted">
                    {t("settings.extensions.version", { version: pkg.version })}
                  </span>
                  <Badge variant="outline">
                    {!pkg.enabled
                      ? t("settings.extensions.off")
                      : pkg.loaded
                        ? t("settings.extensions.loaded")
                        : t("settings.extensions.notLoaded")}
                  </Badge>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="ml-auto text-fault"
                    aria-label={t("settings.extensions.uninstallAria", { name: pkg.name })}
                    onClick={() => setRemoving(pkg)}
                  >
                    {t("settings.extensions.uninstall")}
                  </Button>
                </div>
                <p className="text-sm text-ink-muted">{pkg.description}</p>
                {pkg.capabilities.length > 0 && (
                  <p className="text-xs text-ink-faint">
                    {t("settings.extensions.provides", {
                      capabilities: pkg.capabilities.join(", "),
                    })}
                  </p>
                )}
                {waiting && (
                  <div role="note" className="rounded-md bg-decide-wash px-3 py-2 text-sm">
                    <p className="font-medium">
                      {t("settings.extensions.waitingTitle", { name: pkg.name })}
                    </p>
                    <p className="text-xs text-ink-muted">{t("settings.extensions.waitingHint")}</p>
                  </div>
                )}
                {pkg.permissions.length === 0 ? (
                  <p className="text-xs text-ink-faint">{t("settings.extensions.noPermissions")}</p>
                ) : (
                  <ul className="flex flex-col gap-1">
                    {pkg.permissions.map((perm) => {
                      const text = permissionText(perm.name);
                      return (
                        <li key={perm.name} className="flex flex-wrap items-center gap-2 text-sm">
                          <span className="flex-1">{text}</span>
                          <span className="text-xs text-ink-muted">
                            {perm.state === "granted"
                              ? t("settings.extensions.granted")
                              : perm.state === "denied"
                                ? t("settings.extensions.denied")
                                : t("settings.extensions.asked")}
                          </span>
                          {perm.state !== "granted" && (
                            <Button
                              size="xs"
                              variant="outline"
                              aria-label={t("settings.extensions.allowAria", {
                                permission: text,
                                name: pkg.name,
                              })}
                              onClick={() =>
                                grant.mutate({ id: pkg.id, permission: perm.name, granted: true })
                              }
                            >
                              {t("settings.extensions.allow")}
                            </Button>
                          )}
                          {perm.state !== "denied" && (
                            <Button
                              size="xs"
                              variant="ghost"
                              aria-label={t("settings.extensions.denyAria", {
                                permission: text,
                                name: pkg.name,
                              })}
                              onClick={() =>
                                grant.mutate({ id: pkg.id, permission: perm.name, granted: false })
                              }
                            >
                              {t("settings.extensions.deny")}
                            </Button>
                          )}
                          {perm.state !== "asked" && (
                            <Button
                              size="xs"
                              variant="ghost"
                              aria-label={t("settings.extensions.revokeAria", {
                                permission: text,
                                name: pkg.name,
                              })}
                              onClick={() =>
                                grant.mutate({ id: pkg.id, permission: perm.name, granted: null })
                              }
                            >
                              {t("settings.extensions.revoke")}
                            </Button>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      )}
      <Problem error={grant.error ?? enable.error ?? uninstall.error} />
      <AlertDialog open={removing !== null} onOpenChange={(o) => !o && setRemoving(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {removing && t("settings.extensions.confirmTitle", { name: removing.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>{t("settings.extensions.confirmHint")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => removing && uninstall.mutate(removing.id)}
            >
              {t("settings.extensions.confirmUninstall")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
