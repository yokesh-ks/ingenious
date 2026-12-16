import { type FormEvent, useEffect, useId, useState } from "react";
import { api } from "@/api/client";
import type { ExtensionState, McpServer, McpTransport, SaveMcpServerRequest } from "@/api/types";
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
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { selectClass } from "@/features/sandbox/components/ModelFields";
import { t } from "@/i18n";
import { ReloadExtensionsButton } from "./ReloadExtensionsButton";

/** How an extension's state reads as a badge; `ready` names the ready
 * state, such as "Connected" for a server. */
export function StateBadge({ state, ready }: { state: ExtensionState; ready: string }) {
  const label =
    state === "ready"
      ? ready
      : state === "failed"
        ? t("settings.extensionState.failed")
        : t("settings.extensionState.starting");
  return (
    <Badge
      variant={state === "failed" ? "destructive" : state === "ready" ? "secondary" : "outline"}
    >
      {label}
    </Badge>
  );
}

/** Where a server runs, in one line. */
export function describeTransport(transport: McpTransport): string {
  return transport.type === "stdio"
    ? [transport.command, ...transport.args].join(" ")
    : transport.url;
}

/** The MCP servers the agent can use (PRD §6.1 MCP tools): each with its
 * state, why it failed if it did, and the tools it lists; a form adds one
 * by its command or URL with the sign-in values it needs. */
export default function McpServersSection() {
  const [servers, setServers] = useState<McpServer[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState<McpServer | "new" | null>(null);
  const [removing, setRemoving] = useState<McpServer | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.mcpServers().then(
      (found) => !cancelled && setServers(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const saved = (server: McpServer) => {
    setServers((all) => {
      const list = all ?? [];
      return list.some((s) => s.id === server.id)
        ? list.map((s) => (s.id === server.id ? server : s))
        : [...list, server];
    });
    setEditing(null);
  };

  const remove = (server: McpServer) => {
    setActionError(null);
    api
      .removeMcpServer(server.id)
      .then(
        () => setServers((all) => (all ?? []).filter((s) => s.id !== server.id)),
        (err: Error) => setActionError(err.message),
      )
      .finally(() => setRemoving(null));
  };

  if (error) return <p className="text-sm text-destructive">{error}</p>;
  if (!servers)
    return (
      <p className="text-sm text-muted-foreground">
        {t("settings.mcpServersSection.loadingMcpServers")}
      </p>
    );

  return (
    <>
      <p className="text-sm text-muted-foreground">
        {t("settings.mcpServersSection.anMcpServerGivesThe")}
      </p>
      {actionError && (
        <p role="alert" className="text-sm text-destructive">
          {actionError}
        </p>
      )}
      {servers.length === 0 && editing === null && (
        <p className="text-sm text-muted-foreground">
          {t("settings.mcpServersSection.noMcpServersYet")}
        </p>
      )}
      {servers.length > 0 && (
        <ul aria-label={t("settings.mcpServersSection.mcpServers")} className="flex flex-col gap-2">
          {servers.map((server) => (
            <li key={server.id} className="flex flex-col gap-2 rounded-lg border p-3">
              <div className="flex items-center gap-3">
                <div className="min-w-0 flex-1">
                  <p className="flex items-center gap-2 text-sm font-medium">
                    <span className="truncate">{server.name}</span>
                    <StateBadge
                      state={server.state}
                      ready={t("settings.mcpServersSection.connected")}
                    />
                  </p>
                  <p className="truncate font-mono text-xs text-muted-foreground">
                    {describeTransport(server.transport)}
                  </p>
                </div>
                <Button variant="outline" size="sm" onClick={() => setEditing(server)}>
                  {t("common.edit")}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  aria-label={t("settings.mcpServersSection.removeTheServer", {
                    name: server.name,
                  })}
                  onClick={() => setRemoving(server)}
                >
                  {t("common.remove")}
                </Button>
              </div>
              {server.error && (
                <p
                  className={`whitespace-pre-wrap text-xs ${
                    server.state === "failed" ? "text-destructive" : "text-muted-foreground"
                  }`}
                >
                  {server.state === "ready"
                    ? t("settings.mcpServersSection.lastRestartFailed", { error: server.error })
                    : server.error}
                </p>
              )}
              {server.tools.length > 0 && (
                <ul
                  aria-label={t("settings.mcpServersSection.toolsOf", { name: server.name })}
                  className="flex flex-col gap-1"
                >
                  {server.tools.map((tool) => (
                    <li key={tool.offered_as} className="text-xs">
                      <span className="font-mono">{tool.name}</span>
                      <span className="text-muted-foreground"> — {tool.description}</span>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
      {editing === null ? (
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => setEditing("new")}>
            {t("settings.mcpServersSection.addMcpServer")}
          </Button>
          <ReloadExtensionsButton
            onReloaded={(reloaded) => setServers(reloaded.mcp_servers)}
            onError={setActionError}
          />
        </div>
      ) : (
        <McpServerForm
          key={editing === "new" ? "new" : editing.id}
          server={editing === "new" ? null : editing}
          onCancel={() => setEditing(null)}
          onSaved={saved}
        />
      )}
      <AlertDialog open={removing !== null} onOpenChange={(open) => !open && setRemoving(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("settings.mcpServersSection.removeTheServer2", { name: removing?.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.mcpServersSection.itsToolsStopBeingOffered")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={(event) => {
                event.preventDefault();
                if (removing) remove(removing);
              }}
            >
              {t("common.remove")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

interface SecretRow {
  name: string;
  /** Empty for a saved value that is kept. */
  value: string;
  /** The saved value's hint, for a row that has one. */
  hint: string | null;
}

/** Adds a server, or changes `server`. */
function McpServerForm({
  server,
  onCancel,
  onSaved,
}: {
  server: McpServer | null;
  onCancel: () => void;
  onSaved: (server: McpServer) => void;
}) {
  const [name, setName] = useState(server?.name ?? "");
  const [type, setType] = useState<McpTransport["type"]>(server?.transport.type ?? "stdio");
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
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = useId();

  const setSecret = (index: number, change: Partial<SecretRow>) =>
    setSecrets((rows) => rows.map((row, i) => (i === index ? { ...row, ...change } : row)));

  async function save(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    const request: SaveMcpServerRequest = {
      name,
      transport:
        type === "stdio"
          ? {
              type,
              command,
              args: args
                .split("\n")
                .map((a) => a.trim())
                .filter(Boolean),
            }
          : { type, url },
      secrets: secrets
        .filter((s) => s.name.trim())
        .map((s) => ({
          name: s.name,
          value: s.value === "" && s.hint !== null ? null : s.value,
        })),
    };
    try {
      onSaved(
        server ? await api.updateMcpServer(server.id, request) : await api.addMcpServer(request),
      );
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  }

  const local = type === "stdio";
  return (
    <form
      aria-label={
        server
          ? t("settings.mcpServersSection.change", { name: server.name })
          : t("settings.mcpServersSection.addAnMcpServer")
      }
      onSubmit={save}
      className="flex flex-col gap-3 rounded-lg border p-3"
    >
      <label htmlFor={`${id}-name`} className="flex flex-col gap-1 text-sm">
        {t("common.name")}
        <Input
          id={`${id}-name`}
          value={name}
          placeholder={t("settings.mcpServersSection.docs")}
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      <label htmlFor={`${id}-type`} className="flex flex-col gap-1 text-sm">
        {t("settings.mcpServersSection.runsAs")}
        <select
          id={`${id}-type`}
          className={`${selectClass} sm:max-w-xs`}
          value={type}
          onChange={(e) => setType(e.target.value as McpTransport["type"])}
        >
          <option value="stdio">{t("settings.mcpServersSection.aCommandOnThisComputer")}</option>
          <option value="http">{t("settings.mcpServersSection.aRemoteServerAtA")}</option>
        </select>
      </label>
      {local ? (
        <>
          <label htmlFor={`${id}-command`} className="flex flex-col gap-1 text-sm">
            {t("settings.mcpServersSection.command")}
            <Input
              id={`${id}-command`}
              value={command}
              placeholder={t("settings.mcpServersSection.npx")}
              className="font-mono"
              onChange={(e) => setCommand(e.target.value)}
            />
          </label>
          <label htmlFor={`${id}-args`} className="flex flex-col gap-1 text-sm">
            {t("settings.mcpServersSection.argumentsOneALine")}
            <Textarea
              id={`${id}-args`}
              value={args}
              rows={3}
              className="font-mono"
              onChange={(e) => setArgs(e.target.value)}
            />
          </label>
        </>
      ) : (
        <label htmlFor={`${id}-url`} className="flex flex-col gap-1 text-sm">
          {t("settings.mcpServersSection.url")}
          <Input
            id={`${id}-url`}
            type="url"
            value={url}
            placeholder={t("settings.mcpServersSection.httpsMcpExampleComMcp")}
            className="font-mono"
            onChange={(e) => setUrl(e.target.value)}
          />
        </label>
      )}
      <fieldset className="flex flex-col gap-2">
        <legend className="text-sm">
          {local
            ? t("settings.mcpServersSection.signInEnvironment")
            : t("settings.mcpServersSection.signInHeaders")}
        </legend>
        <p className="text-xs text-muted-foreground">
          {t("settings.mcpServersSection.storedEncryptedAndNeverShown")}{" "}
          {local
            ? t("settings.mcpServersSection.forExampleApiTokenIf")
            : t("settings.mcpServersSection.forExampleAuthorizationWithThe")}
        </p>
        {secrets.map((secret, index) => (
          // Rows have no id of their own; their order is stable while editing.
          // biome-ignore lint/suspicious/noArrayIndexKey: see above
          <div key={index} className="flex gap-2">
            <Input
              aria-label={t("settings.mcpServersSection.signInName")}
              value={secret.name}
              placeholder={local ? "API_TOKEN" : t("settings.mcpServersSection.authorization")}
              className="font-mono"
              onChange={(e) => setSecret(index, { name: e.target.value })}
            />
            <Input
              aria-label={t("settings.mcpServersSection.valueOf", {
                value: secret.name || t("settings.mcpServersSection.theSignIn"),
              })}
              type="password"
              autoComplete="off"
              value={secret.value}
              placeholder={
                secret.hint
                  ? t("settings.mcpServersSection.saved", { hint: secret.hint })
                  : t("settings.mcpServersSection.value")
              }
              onChange={(e) => setSecret(index, { value: e.target.value })}
            />
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setSecrets((rows) => rows.filter((_, i) => i !== index))}
            >
              {t("common.remove")}
            </Button>
          </div>
        ))}
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="self-start"
          onClick={() => setSecrets((rows) => [...rows, { name: "", value: "", hint: null }])}
        >
          {t("settings.mcpServersSection.addSignInValue")}
        </Button>
      </fieldset>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <div className="flex gap-2">
        <Button type="submit" disabled={busy}>
          {busy
            ? t("settings.mcpServersSection.starting")
            : server
              ? t("settings.mcpServersSection.saveAndRestart")
              : t("settings.mcpServersSection.addServer")}
        </Button>
        <Button type="button" variant="ghost" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
      </div>
    </form>
  );
}
