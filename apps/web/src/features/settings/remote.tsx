import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import QRCode from "qrcode";
import { useEffect, useState } from "react";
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
import { hostKeys, useHost } from "@/host";
import { relative, t, tn } from "@/i18n";
import { usePlatform } from "@/platform";
import type {
  ApiKey,
  ApiKeyScope,
  CreatedApiKey,
  DeviceInfo,
  DeviceList,
  NetworkAccess,
  PairingStatus,
  RemoteCapability,
  RemoteControlStatus,
  RemotePolicy,
} from "@/protocol";
import { Block, Problem, Reading } from "./parts";

const enc = encodeURIComponent;
const devicesKey = hostKeys.list("devices");
const remoteKey = hostKeys.list("remote-control");

const PLATFORM: Record<string, () => string> = {
  android: () => t("settings.pairing.platform.android"),
  desktop: () => t("settings.pairing.platform.desktop"),
  extension: () => t("settings.pairing.platform.extension"),
  ios: () => t("settings.pairing.platform.ios"),
  web: () => t("settings.pairing.platform.web"),
};
export const platformLabel = (p: string) => PLATFORM[p]?.() ?? t("settings.pairing.platform.other");

function QrCode({ text }: { text: string }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    QRCode.toDataURL(text, { margin: 1, width: 192 })
      .then((url) => live && setSrc(url))
      .catch(() => live && setSrc(null));
    return () => {
      live = false;
    };
  }, [text]);
  return src ? (
    <img src={src} alt={t("settings.pairing.qrAria")} className="size-48 rounded-md bg-white p-1" />
  ) : null;
}

function PairingCode() {
  const host = useHost();
  const platform = usePlatform();
  const queries = useQueryClient();
  const key = hostKeys.detail("settings", "pairing");
  const status = useQuery({
    queryKey: key,
    queryFn: () => host.get<PairingStatus>("/api/pairing"),
  });
  const refresh = useMutation({
    mutationFn: () => host.post<PairingStatus>("/api/pairing/refresh", {}),
    onSuccess: (next) => queries.setQueryData(key, next),
  });
  const network = useMutation({
    mutationFn: (value: NetworkAccess) =>
      host.put<PairingStatus>("/api/pairing/network", { network: value }),
    onSuccess: (next) => queries.setQueryData(key, next),
  });
  const [confirmLan, setConfirmLan] = useState(false);
  const data = status.data;
  if (!data) return <Reading text={t("settings.pairing.loading")} />;
  const expired = Number(data.expires_at) <= status.dataUpdatedAt;
  return (
    <>
      <Block title={t("settings.pairing.codeTitle")} about={t("settings.pairing.codeHint")}>
        {expired ? (
          <p className="text-sm text-decide">{t("settings.pairing.expired")}</p>
        ) : (
          <div className="flex flex-wrap items-start gap-4">
            <QrCode text={data.link} />
            <div className="flex min-w-0 flex-1 flex-col gap-2">
              <code className="break-all rounded bg-surface-sunken px-2 py-1 font-mono text-xs">
                {data.link}
              </code>
              <span className="text-xs text-ink-muted">
                {t("settings.pairing.expiresIn", { when: relative(Number(data.expires_at)) })}
              </span>
              <div className="flex gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => void platform.copyText(data.link)}
                >
                  {t("settings.pairing.copyLink")}
                </Button>
              </div>
            </div>
          </div>
        )}
        <Button
          size="sm"
          variant="ghost"
          className="self-start"
          disabled={refresh.isPending}
          onClick={() => refresh.mutate()}
        >
          {t("settings.pairing.refresh")}
        </Button>
        <p className="text-xs text-ink-faint">{tn("settings.pairing.devices", data.devices)}</p>
      </Block>
      <Block title={t("settings.pairing.networkTitle")}>
        <div className="flex items-center gap-2">
          <Switch
            id="pair-lan"
            checked={data.network === "lan"}
            onCheckedChange={(on) => (on ? setConfirmLan(true) : network.mutate("loopback"))}
          />
          <Label htmlFor="pair-lan" className="font-normal">
            {t("settings.pairing.networkSwitch")}
          </Label>
        </div>
        <p className="text-sm text-ink-muted">
          {data.network === "lan" ? t("settings.pairing.lanOn") : t("settings.pairing.loopbackOn")}
        </p>
        {data.addresses.length > 0 && (
          <div className="flex flex-col gap-1">
            <span className="text-xs text-ink-muted">{t("settings.pairing.addresses")}</span>
            <ul className="flex flex-wrap gap-1">
              {data.addresses.map((a) => (
                <li key={a}>
                  <code className="rounded bg-surface-sunken px-1.5 py-0.5 font-mono text-xs">
                    {a}
                  </code>
                </li>
              ))}
            </ul>
          </div>
        )}
        <Problem error={network.error ?? refresh.error} />
      </Block>
      <AlertDialog open={confirmLan} onOpenChange={setConfirmLan}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("settings.pairing.confirmTitle")}</AlertDialogTitle>
            <AlertDialogDescription>{t("settings.pairing.confirmHint")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction onClick={() => network.mutate("lan")}>
              {t("settings.pairing.confirmLan")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

function useDevices() {
  const host = useHost();
  const queries = useQueryClient();
  const refresh = () => {
    void queries.invalidateQueries({ queryKey: devicesKey });
    void queries.invalidateQueries({ queryKey: remoteKey });
  };
  return {
    list: useQuery({ queryKey: devicesKey, queryFn: () => host.get<DeviceList>("/api/devices") }),
    rename: useMutation({
      mutationFn: ({ id, name }: { id: string; name: string }) =>
        host.put<DeviceList>(`/api/devices/${enc(id)}/name`, { name }),
      onSuccess: refresh,
    }),
    revoke: useMutation({
      mutationFn: (id: string) => host.post<DeviceList>(`/api/devices/${enc(id)}/revoke`, {}),
      onSuccess: refresh,
    }),
  };
}

function Devices() {
  const { list, rename, revoke } = useDevices();
  const [editing, setEditing] = useState<{ id: string; name: string } | null>(null);
  const [revoking, setRevoking] = useState<DeviceInfo | null>(null);
  if (!list.data) return <Reading text={t("settings.pairing.devicesLoading")} />;
  return (
    <Block title={t("settings.pairing.devicesTitle")}>
      {list.data.devices.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.pairing.noDevices")}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
          {list.data.devices.map((d) => (
            <li key={d.id} className="flex flex-wrap items-center gap-2 px-3 py-2">
              {editing?.id === d.id ? (
                <form
                  className="flex flex-1 gap-2"
                  onSubmit={(e) => {
                    e.preventDefault();
                    rename.mutate(editing, { onSuccess: () => setEditing(null) });
                  }}
                >
                  <Input
                    aria-label={t("settings.pairing.nameAria")}
                    value={editing.name}
                    onChange={(e) => setEditing({ id: d.id, name: e.target.value })}
                    className="h-8 max-w-xs"
                  />
                  <Button size="sm" type="submit">
                    {t("settings.pairing.save")}
                  </Button>
                  <Button size="sm" variant="ghost" type="button" onClick={() => setEditing(null)}>
                    {t("common.cancel")}
                  </Button>
                </form>
              ) : (
                <>
                  <span className="font-medium">{d.name}</span>
                  <Badge variant="outline">{platformLabel(d.platform)}</Badge>
                  <span className="text-xs text-ink-faint">
                    {d.revoked_at !== null
                      ? t("settings.pairing.revoked")
                      : d.last_seen !== null
                        ? t("settings.pairing.lastSeen", { when: relative(Number(d.last_seen)) })
                        : t("settings.pairing.neverSeen")}
                  </span>
                  {d.revoked_at === null && (
                    <span className="ml-auto flex gap-1">
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label={t("settings.pairing.renameAria", { name: d.name })}
                        onClick={() => setEditing({ id: d.id, name: d.name })}
                      >
                        {t("settings.pairing.rename")}
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-fault"
                        aria-label={t("settings.pairing.revokeAria", { name: d.name })}
                        onClick={() => setRevoking(d)}
                      >
                        {t("settings.pairing.revoke")}
                      </Button>
                    </span>
                  )}
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      <Problem error={rename.error ?? revoke.error} />
      <AlertDialog open={revoking !== null} onOpenChange={(o) => !o && setRevoking(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {revoking && t("settings.pairing.revokeTitle", { name: revoking.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>{t("settings.pairing.revokeHint")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => revoking && revoke.mutate(revoking.id)}
            >
              {t("settings.pairing.confirmRevoke")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Block>
  );
}

export function Pairing() {
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.pairing.intro")}</p>
      <PairingCode />
      <Devices />
    </div>
  );
}

export const CAPABILITIES: Array<[RemoteCapability, () => string, () => string]> = [
  [
    "chat",
    () => t("settings.remote.capability.chat"),
    () => t("settings.remote.capability.chatHint"),
  ],
  [
    "workbench_view",
    () => t("settings.remote.capability.workbenchView"),
    () => t("settings.remote.capability.workbenchViewHint"),
  ],
  [
    "workbench_control",
    () => t("settings.remote.capability.workbenchControl"),
    () => t("settings.remote.capability.workbenchControlHint"),
  ],
  [
    "terminal",
    () => t("settings.remote.capability.terminal"),
    () => t("settings.remote.capability.terminalHint"),
  ],
  [
    "file_operations",
    () => t("settings.remote.capability.fileOperations"),
    () => t("settings.remote.capability.fileOperationsHint"),
  ],
  [
    "bot_approvals",
    () => t("settings.remote.capability.botApprovals"),
    () => t("settings.remote.capability.botApprovalsHint"),
  ],
  [
    "usage",
    () => t("settings.remote.capability.usage"),
    () => t("settings.remote.capability.usageHint"),
  ],
];

function DeviceAccessCard({ device }: { device: DeviceInfo }) {
  const host = useHost();
  const queries = useQueryClient();
  const save = useMutation({
    mutationFn: (access: { capabilities: RemoteCapability[]; policy: RemotePolicy }) =>
      host.put<DeviceInfo>(`/api/devices/${enc(device.id)}/access`, access),
    onSuccess: () => void queries.invalidateQueries({ queryKey: remoteKey }),
  });
  const send = (capabilities: RemoteCapability[], policy: RemotePolicy) =>
    save.mutate({ capabilities, policy });
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex items-center gap-2">
        <span className="font-medium">{device.name}</span>
        <Badge variant="outline">{platformLabel(device.platform)}</Badge>
      </div>
      <ul className="grid gap-2 sm:grid-cols-2">
        {CAPABILITIES.map(([cap, label, hint]) => (
          <li key={cap} className="flex items-start gap-2">
            <Checkbox
              id={`${device.id}-${cap}`}
              checked={device.capabilities.includes(cap)}
              aria-label={t("settings.remote.capabilityAria", {
                capability: label(),
                device: device.name,
              })}
              onCheckedChange={(on) =>
                send(
                  on ? [...device.capabilities, cap] : device.capabilities.filter((c) => c !== cap),
                  device.policy,
                )
              }
            />
            <Label
              htmlFor={`${device.id}-${cap}`}
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {label()}
              <span className="text-xs text-ink-muted">{hint()}</span>
            </Label>
          </li>
        ))}
      </ul>
      <fieldset className="flex flex-col gap-1.5">
        <legend className="mb-1 text-sm font-medium">{t("settings.remote.policy")}</legend>
        <RadioGroup
          value={device.policy}
          onValueChange={(v) => send(device.capabilities, v as RemotePolicy)}
        >
          <div className="flex items-start gap-2">
            <RadioGroupItem id={`${device.id}-ask`} value="ask_for_changes" />
            <Label
              htmlFor={`${device.id}-ask`}
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {t("settings.remote.policyAsk")}
              <span className="text-xs text-ink-muted">{t("settings.remote.policyAskHint")}</span>
            </Label>
          </div>
          <div className="flex items-start gap-2">
            <RadioGroupItem id={`${device.id}-allow`} value="always_allow" />
            <Label
              htmlFor={`${device.id}-allow`}
              className="flex flex-col items-start gap-0.5 font-normal"
            >
              {t("settings.remote.policyAllow")}
              <span className="text-xs text-ink-muted">{t("settings.remote.policyAllowHint")}</span>
            </Label>
          </div>
        </RadioGroup>
      </fieldset>
      <Problem error={save.error} />
    </li>
  );
}

export function RemoteControl() {
  const host = useHost();
  const queries = useQueryClient();
  const status = useQuery({
    queryKey: remoteKey,
    queryFn: () => host.get<RemoteControlStatus>("/api/remote-control"),
    refetchInterval: 5000,
  });
  const answer = useMutation({
    mutationFn: ({ id, approve }: { id: string; approve: boolean }) =>
      host.post(`/api/remote-control/approvals/${enc(id)}`, { approve }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: remoteKey }),
  });
  const data = status.data;
  if (!data) return <Reading text={t("settings.remote.loading")} />;
  const devices = data.devices.filter((d) => d.revoked_at === null);
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.remote.intro")}</p>
      {data.active > 0 && <p className="text-sm">{tn("settings.remote.active", data.active)}</p>}
      {data.pending.length > 0 && (
        <section
          aria-label={t("settings.remote.pendingTitle")}
          className="flex flex-col gap-2 rounded-lg border border-decide/40 bg-decide-wash p-4"
        >
          <h3 className="text-sm font-medium">{t("settings.remote.pendingTitle")}</h3>
          <ul className="flex flex-col gap-2">
            {data.pending.map((a) => (
              <li key={a.id} className="flex flex-wrap items-center gap-2 text-sm">
                <span className="flex-1">
                  {t("settings.remote.pendingAsks", { device: a.device_name })}{" "}
                  <code className="font-mono text-xs">
                    {a.method} {a.path}
                  </code>
                </span>
                <span className="text-xs text-ink-muted">
                  {t("settings.remote.pendingExpires", { when: relative(Number(a.expires_at)) })}
                </span>
                <Button
                  size="sm"
                  aria-label={t("settings.remote.allowAria", { device: a.device_name })}
                  onClick={() => answer.mutate({ id: a.id, approve: true })}
                >
                  {t("settings.remote.allow")}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  aria-label={t("settings.remote.denyAria", { device: a.device_name })}
                  onClick={() => answer.mutate({ id: a.id, approve: false })}
                >
                  {t("settings.remote.deny")}
                </Button>
              </li>
            ))}
          </ul>
          <Problem error={answer.error} />
        </section>
      )}
      {devices.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {t("settings.remote.noDevices")}{" "}
          <Link
            to="/settings/$section"
            params={{ section: "pairing" }}
            className="text-cobalt underline-offset-2 hover:underline"
          >
            {t("settings.remote.pairLink")}
          </Link>
        </p>
      ) : (
        <ul className="flex flex-col gap-3">
          {devices.map((d) => (
            <DeviceAccessCard key={d.id} device={d} />
          ))}
        </ul>
      )}
      <Block title={t("settings.remote.auditTitle")}>
        {data.audit.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("settings.remote.auditEmpty")}</p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {data.audit.map((a) => (
              <li key={`${a.at}-${a.device_id}-${a.path}`} className="flex gap-3">
                <span className="w-24 shrink-0 text-xs text-ink-faint">
                  {relative(Number(a.at))}
                </span>
                <span className="w-32 shrink-0 truncate text-xs">
                  {a.device_name || t("settings.remote.unknownDevice")}
                </span>
                <code className="min-w-0 flex-1 truncate font-mono text-xs">
                  {a.method} {a.path}
                </code>
                <span className={a.status >= 400 ? "text-xs text-fault" : "text-xs text-ink-muted"}>
                  {a.status === 403 ? t("settings.remote.refused") : a.status}
                </span>
              </li>
            ))}
          </ul>
        )}
      </Block>
    </div>
  );
}

const SCOPES: Array<[ApiKeyScope, () => string]> = [
  ["models", () => t("settings.localApi.scopeModels")],
  ["chat", () => t("settings.localApi.scopeChat")],
  ["mcp", () => t("settings.localApi.scopeMcp")],
];

export function LocalApi() {
  const host = useHost();
  const platform = usePlatform();
  const queries = useQueryClient();
  const key = hostKeys.list("api-keys");
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<ApiKey[]>("/api/settings/api-keys"),
  });
  const create = useMutation({
    mutationFn: (body: { name: string; scopes: ApiKeyScope[]; rate_limit_per_minute: number }) =>
      host.post<CreatedApiKey>("/api/settings/api-keys", body),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const revoke = useMutation({
    mutationFn: (id: string) => host.delete(`/api/settings/api-keys/${enc(id)}`),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const [name, setName] = useState("");
  const [scopes, setScopes] = useState<ApiKeyScope[]>(["models", "chat"]);
  const [rate, setRate] = useState("60");
  const [made, setMade] = useState<CreatedApiKey | null>(null);
  const base = `${host.base.replace(/\/$/, "")}/v1`;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("settings.localApi.intro")}</p>
      <dl className="grid grid-cols-[8rem_1fr] gap-x-3 gap-y-1 text-sm">
        <dt className="text-ink-muted">{t("settings.localApi.baseUrl")}</dt>
        <dd className="font-mono text-xs">{base}</dd>
        <dt className="text-ink-muted">{t("settings.localApi.mcpUrl")}</dt>
        <dd className="font-mono text-xs">{`${host.base.replace(/\/$/, "")}/mcp`}</dd>
      </dl>
      {made ? (
        <div
          role="status"
          className="flex flex-col gap-2 rounded-lg border border-done/40 bg-done-wash p-4"
        >
          <p className="text-sm font-medium">
            {t("settings.localApi.copyNow", { name: made.record.name })}
          </p>
          <code className="break-all rounded bg-surface px-2 py-1 font-mono text-xs">
            {made.key}
          </code>
          <div className="flex gap-2">
            <Button size="sm" variant="outline" onClick={() => void platform.copyText(made.key)}>
              {t("common.copy")}
            </Button>
            <Button size="sm" onClick={() => setMade(null)}>
              {t("settings.localApi.done")}
            </Button>
          </div>
        </div>
      ) : (
        <Block title={t("settings.localApi.newKey")}>
          <form
            className="flex flex-col gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              create.mutate(
                { name: name.trim(), scopes, rate_limit_per_minute: Number(rate) || 0 },
                { onSuccess: (r) => (setMade(r), setName("")) },
              );
            }}
          >
            <div className="flex flex-wrap gap-3">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="api-name">{t("settings.localApi.name")}</Label>
                <Input
                  id="api-name"
                  required
                  value={name}
                  placeholder={t("settings.localApi.namePlaceholder")}
                  onChange={(e) => setName(e.target.value)}
                  className="w-56"
                />
              </div>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="api-rate">{t("settings.localApi.rateLimit")}</Label>
                <Input
                  id="api-rate"
                  inputMode="numeric"
                  value={rate}
                  onChange={(e) => setRate(e.target.value)}
                  className="w-28"
                />
              </div>
            </div>
            <fieldset className="flex flex-wrap gap-4">
              <legend className="mb-1 text-sm font-medium">{t("settings.localApi.scopes")}</legend>
              {SCOPES.map(([scope, label]) => (
                <div key={scope} className="flex items-center gap-2">
                  <Checkbox
                    id={`scope-${scope}`}
                    checked={scopes.includes(scope)}
                    onCheckedChange={(on) =>
                      setScopes(on ? [...scopes, scope] : scopes.filter((s) => s !== scope))
                    }
                  />
                  <Label htmlFor={`scope-${scope}`} className="font-normal">
                    {label()}
                  </Label>
                </div>
              ))}
            </fieldset>
            <Button
              type="submit"
              className="self-start"
              disabled={!name.trim() || scopes.length === 0 || create.isPending}
            >
              {t("settings.localApi.create")}
            </Button>
            <Problem error={create.error} />
          </form>
        </Block>
      )}
      <Block title={t("settings.localApi.keys")}>
        {(list.data ?? []).length === 0 ? (
          <p className="text-sm text-ink-muted">{t("settings.localApi.noKeys")}</p>
        ) : (
          <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
            {(list.data ?? []).map((k) => (
              <li key={k.id} className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
                <span className="font-medium">{k.name}</span>
                <code className="font-mono text-xs text-ink-muted">{k.prefix}…</code>
                <span className="text-xs text-ink-muted">
                  {k.scopes.map((s) => SCOPES.find(([x]) => x === s)?.[1]() ?? s).join(", ")}
                </span>
                <span className="text-xs text-ink-faint">
                  {t("settings.localApi.perMinute", { count: String(k.rate_limit_per_minute) })}
                </span>
                <span className="text-xs text-ink-faint">
                  {k.last_used_at
                    ? t("settings.localApi.lastUsed", { when: relative(k.last_used_at) })
                    : t("settings.localApi.neverUsed")}
                </span>
                <Button
                  size="sm"
                  variant="ghost"
                  className="ml-auto text-fault"
                  onClick={() => {
                    if (window.confirm(t("settings.localApi.confirmRevoke"))) revoke.mutate(k.id);
                  }}
                >
                  {t("settings.localApi.revoke")}
                </Button>
              </li>
            ))}
          </ul>
        )}
        <Problem error={revoke.error} />
      </Block>
    </div>
  );
}
