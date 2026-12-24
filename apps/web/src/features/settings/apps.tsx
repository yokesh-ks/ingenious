import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import { usePlatform } from "@/platform";
import type { Connector, ConnectorAuthorize } from "@/protocol";
import { Problem, Reading } from "./parts";

const key = hostKeys.list("connectors");

/** The address of connector `id`, or of one part of it. */
export const appPath = (id: string, part = "") =>
  `/api/connectors/${encodeURIComponent(id)}${part ? `/${part}` : ""}`;

function useConnectors() {
  const host = useHost();
  const queries = useQueryClient();
  const put = (next: Connector[]) => queries.setQueryData(key, next);
  return {
    list: useQuery({ queryKey: key, queryFn: () => host.get<Connector[]>("/api/connectors") }),
    client: useMutation({
      mutationFn: ({
        id,
        client_id,
        client_secret,
      }: {
        id: string;
        client_id: string;
        client_secret: string;
      }) => host.put<Connector[]>(appPath(id, "client"), { client_id, client_secret }),
      onSuccess: put,
    }),
    authorize: useMutation({
      mutationFn: (id: string) => host.post<ConnectorAuthorize>(appPath(id, "authorize"), {}),
    }),
    token: useMutation({
      mutationFn: ({ id, token }: { id: string; token: string }) =>
        host.post<Connector[]>(appPath(id, "key"), { token }),
      onSuccess: put,
    }),
    settings: useMutation({
      mutationFn: ({ id, ask }: { id: string; ask: boolean }) =>
        host.put<Connector[]>(appPath(id, "settings"), { ask_every_time: ask }),
      onSuccess: put,
    }),
    revoke: useMutation({
      mutationFn: (id: string) => host.delete(appPath(id)),
      onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
    }),
  };
}

function AppCard({ app }: { app: Connector }) {
  const { client, authorize, token, settings, revoke, list } = useConnectors();
  const platform = usePlatform();
  const [changing, setChanging] = useState(!app.client_saved);
  const [id, setId] = useState("");
  const [secret, setSecret] = useState("");
  const [pat, setPat] = useState("");
  const [signIn, setSignIn] = useState<string | null>(null);
  const failure = client.error ?? authorize.error ?? token.error ?? settings.error ?? revoke.error;
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{app.name}</span>
        <Badge variant={app.connected ? "secondary" : "outline"}>
          {app.connected
            ? t("settings.connectedApps.connected")
            : t("settings.connectedApps.notConnected")}
        </Badge>
        {app.connected && app.account && (
          <span className="text-sm text-ink-muted">
            {t("settings.connectedApps.connectedAs", { account: app.account })}
          </span>
        )}
        {app.connected_at !== null && (
          <span className="text-xs text-ink-faint">{relative(app.connected_at)}</span>
        )}
        {app.connected && (
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto text-fault"
            disabled={revoke.isPending}
            onClick={() => revoke.mutate(app.id)}
          >
            {t("settings.connectedApps.revoke")}
          </Button>
        )}
      </div>
      {app.connected ? (
        <div className="flex items-start gap-2">
          <Switch
            id={`ask-${app.id}`}
            checked={app.ask_every_time}
            onCheckedChange={(ask) => settings.mutate({ id: app.id, ask })}
          />
          <Label
            htmlFor={`ask-${app.id}`}
            className="flex flex-col items-start gap-0.5 font-normal"
          >
            {t("settings.connectedApps.askEveryTime")}
            {!app.ask_every_time && (
              <span className="text-xs text-ink-muted">
                {t("settings.connectedApps.askOffNote")}
              </span>
            )}
          </Label>
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          {changing ? (
            <form
              className="flex flex-col gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                client.mutate(
                  { id: app.id, client_id: id.trim(), client_secret: secret.trim() },
                  { onSuccess: () => (setChanging(false), setSecret("")) },
                );
              }}
            >
              <p className="text-sm text-ink-muted">
                {t("settings.connectedApps.makeOauthApp")}{" "}
                <a
                  href={app.setup_url}
                  target="_blank"
                  rel="noreferrer"
                  className="text-cobalt underline-offset-2 hover:underline"
                >
                  {t("settings.connectedApps.makeAt", { app: app.name })}
                </a>
              </p>
              <p className="text-xs text-ink-muted">
                {t("settings.connectedApps.redirectUrl")}{" "}
                <code className="font-mono">{app.redirect_uri}</code>
              </p>
              <div className="flex flex-wrap gap-2">
                <Input
                  aria-label={t("settings.connectedApps.clientId")}
                  placeholder={t("settings.connectedApps.clientId")}
                  value={id}
                  onChange={(e) => setId(e.target.value)}
                  className="w-56"
                />
                <Input
                  type="password"
                  autoComplete="off"
                  aria-label={t("settings.connectedApps.clientSecret")}
                  placeholder={t("settings.connectedApps.clientSecret")}
                  value={secret}
                  onChange={(e) => setSecret(e.target.value)}
                  className="w-56"
                />
                <Button type="submit" disabled={!id.trim() || !secret.trim() || client.isPending}>
                  {t("settings.connectedApps.saveClient")}
                </Button>
              </div>
            </form>
          ) : (
            <div className="flex flex-wrap items-center gap-2">
              <Button
                disabled={authorize.isPending}
                onClick={() => authorize.mutate(app.id, { onSuccess: (r) => setSignIn(r.url) })}
              >
                {t("settings.connectedApps.signIn", { app: app.name })}
              </Button>
              <Button variant="ghost" onClick={() => setChanging(true)}>
                {t("settings.connectedApps.changeClient")}
              </Button>
            </div>
          )}
          {signIn && (
            <p className="flex flex-wrap items-center gap-2 text-sm">
              <Button size="sm" variant="outline" onClick={() => platform.openExternal(signIn)}>
                {t("settings.connectedApps.openSignIn", { app: app.name })}
              </Button>
              <span className="text-ink-muted">{t("settings.connectedApps.thenRefresh")}</span>
              <Button size="sm" variant="ghost" onClick={() => void list.refetch()}>
                {t("settings.connectedApps.refresh")}
              </Button>
            </p>
          )}
          {app.takes_key && (
            <form
              className="flex flex-col gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                token.mutate({ id: app.id, token: pat.trim() }, { onSuccess: () => setPat("") });
              }}
            >
              <span className="text-sm text-ink-muted">{t("settings.connectedApps.orToken")}</span>
              <div className="flex gap-2">
                <Input
                  type="password"
                  autoComplete="off"
                  aria-label={t("settings.connectedApps.token")}
                  placeholder={t("settings.connectedApps.token")}
                  value={pat}
                  onChange={(e) => setPat(e.target.value)}
                  className="max-w-sm font-mono"
                />
                <Button type="submit" variant="outline" disabled={!pat.trim() || token.isPending}>
                  {t("settings.connectedApps.connectWithToken")}
                </Button>
              </div>
            </form>
          )}
        </div>
      )}
      {app.actions.length > 0 && (
        <ul className="flex flex-wrap gap-1">
          {app.actions.map((a) => (
            <li key={a.name}>
              <Badge variant="outline" title={a.description}>
                {a.name}
              </Badge>
            </li>
          ))}
        </ul>
      )}
      <Problem error={failure} />
    </li>
  );
}

/** Apps bots can act in: OAuth or token sign-in, and whether each action asks first. */
export function ConnectedApps() {
  const { list } = useConnectors();
  if (!list.data) return <Reading text={t("settings.connectedApps.reading")} />;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.connectedApps.intro")}</p>
      <ul className="flex flex-col gap-3">
        {list.data.map((app) => (
          <AppCard key={app.id} app={app} />
        ))}
      </ul>
    </div>
  );
}
