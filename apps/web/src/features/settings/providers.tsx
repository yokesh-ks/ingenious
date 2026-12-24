import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, CircleCheck, CircleDashed, CircleX } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { t, tn } from "@/i18n";
import type {
  AddCustomProviderRequest,
  ApiProtocol,
  OllamaStatus,
  ProviderKeyStatus,
  ProviderKeyTest,
} from "@/protocol";
import { Block, lines, Problem, Reading } from "./parts";

const enc = encodeURIComponent;
const key = hostKeys.list("settings-providers");

function useProviders() {
  const host = useHost();
  const queries = useQueryClient();
  const refresh = () => {
    void queries.invalidateQueries({ queryKey: key });
    void queries.invalidateQueries({ queryKey: hostKeys.all("models") });
  };
  return {
    list: useQuery({
      queryKey: key,
      queryFn: () => host.get<ProviderKeyStatus[]>("/api/settings/providers"),
    }),
    setKey: useMutation({
      mutationFn: ({ id, value }: { id: string; value: string }) =>
        host.put<ProviderKeyStatus>(`/api/settings/providers/${enc(id)}/key`, { key: value }),
      onSuccess: refresh,
    }),
    customize: useMutation({
      mutationFn: ({ id, baseUrl }: { id: string; baseUrl: string | null }) =>
        host.put<ProviderKeyStatus>(`/api/settings/providers/${enc(id)}/customization`, {
          base_url: baseUrl,
          models: null,
        }),
      onSuccess: refresh,
    }),
    test: useMutation({
      mutationFn: (id: string) =>
        host.post<ProviderKeyTest>(`/api/settings/providers/${enc(id)}/key/test`, {}),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (p: ProviderKeyStatus) =>
        p.custom
          ? host.delete(`/api/settings/custom-providers/${enc(p.provider)}`)
          : host.delete(`/api/settings/providers/${enc(p.provider)}/key`),
      onSuccess: refresh,
    }),
    addCustom: useMutation({
      mutationFn: (body: AddCustomProviderRequest) =>
        host.post<ProviderKeyStatus>("/api/settings/custom-providers", body),
      onSuccess: refresh,
    }),
  };
}

/** A provider counts as connected once a key is saved or found in the environment. */
export const isConnected = (p: ProviderKeyStatus) => p.source !== null || p.custom;

function KeyState({ valid }: { valid: boolean | null }) {
  if (valid === true)
    return (
      <span className="inline-flex items-center gap-1 text-xs text-done">
        <CircleCheck aria-hidden className="size-3.5" />
        {t("settings.providerKeys.keyValid")}
      </span>
    );
  if (valid === false)
    return (
      <span className="inline-flex items-center gap-1 text-xs text-fault">
        <CircleX aria-hidden className="size-3.5" />
        {t("settings.providerKeys.keyNotValid")}
      </span>
    );
  return (
    <span className="inline-flex items-center gap-1 text-xs text-ink-muted">
      <CircleDashed aria-hidden className="size-3.5" />
      {t("settings.providerKeys.keyNotTested")}
    </span>
  );
}

function KeyPanel({ provider, onBack }: { provider: ProviderKeyStatus; onBack: () => void }) {
  const { setKey, customize } = useProviders();
  const [value, setValue] = useState("");
  const [custom, setCustom] = useState(provider.base_url !== null);
  const [baseUrl, setBaseUrl] = useState(provider.base_url ?? "");
  const busy = setKey.isPending || customize.isPending;
  return (
    <div className="flex flex-col gap-4">
      <Button variant="ghost" size="sm" className="gap-1.5 self-start" onClick={onBack}>
        <ArrowLeft aria-hidden />
        {t("settings.providerPanel.backToProviders")}
      </Button>
      <form
        aria-label={t("settings.providerKeyPanel.connectName", { name: provider.name })}
        className="flex flex-col gap-4 rounded-lg border border-line p-4"
        onSubmit={async (e) => {
          e.preventDefault();
          const url = custom ? baseUrl.trim() || null : null;
          if (url !== provider.base_url)
            await customize.mutateAsync({ id: provider.provider, baseUrl: url });
          if (value.trim())
            await setKey.mutateAsync({ id: provider.provider, value: value.trim() });
          onBack();
        }}
      >
        <h3 className="font-medium">
          {t("settings.providerKeyPanel.connectName", { name: provider.name })}
        </h3>
        <p className="text-sm text-ink-muted">{provider.description}</p>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="provider-key">
            {t("settings.providerKeyPanel.apiKey", { name: provider.name })}
          </Label>
          <Input
            id="provider-key"
            type="password"
            autoComplete="off"
            value={value}
            placeholder={
              provider.source === "settings"
                ? t("settings.providerKeyPanel.enterANewKey")
                : provider.source === "environment"
                  ? t("settings.providerKeyPanel.leaveBlankToUse", { env: provider.env_var })
                  : t("settings.providerKeyPanel.pasteYourApiKey")
            }
            onChange={(e) => setValue(e.target.value)}
            className="max-w-md font-mono"
          />
          <span className="text-xs text-ink-faint">
            {provider.source === "environment"
              ? t("settings.providerKeyPanel.detected", { env: provider.env_var })
              : t("settings.providerKeyPanel.thisKeyIsEncryptedStored")}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <Switch id="provider-custom-url" checked={custom} onCheckedChange={setCustom} />
          <Label htmlFor="provider-custom-url" className="font-normal">
            {t("settings.providerKeyPanel.useCustomBaseUrl")}
          </Label>
        </div>
        {custom && (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="provider-url">{t("settings.providerKeyPanel.baseUrl")}</Label>
            <Input
              id="provider-url"
              type="url"
              value={baseUrl}
              placeholder={provider.default_base_url}
              onChange={(e) => setBaseUrl(e.target.value)}
              className="max-w-md"
            />
            <span className="text-xs text-ink-faint">
              {t("settings.providerKeyPanel.default", {
                default_base_url: provider.default_base_url,
              })}
            </span>
          </div>
        )}
        <Button
          type="submit"
          className="self-start"
          disabled={busy || (!value.trim() && !provider.source && !custom)}
        >
          {t("settings.providerKeyPanel.connect")}
        </Button>
        <Problem error={setKey.error ?? customize.error} />
      </form>
    </div>
  );
}

/** A custom provider id: lowercase, starting with a letter. */
export const isProviderId = (id: string) => /^[a-z][a-z0-9-]*$/.test(id);

function CustomPanel({ onBack }: { onBack: () => void }) {
  const { addCustom } = useProviders();
  const [id, setId] = useState("");
  const [name, setName] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [protocol, setProtocol] = useState<ApiProtocol>("openai_chat");
  const [value, setValue] = useState("");
  const [models, setModels] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-4">
      <Button variant="ghost" size="sm" className="gap-1.5 self-start" onClick={onBack}>
        <ArrowLeft aria-hidden />
        {t("settings.providerPanel.backToProviders")}
      </Button>
      <form
        aria-label={t("settings.customProviderPanel.customProvider")}
        className="flex flex-col gap-4 rounded-lg border border-line p-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (!isProviderId(id))
            return setProblem(t("settings.customProviderPanel.lowercaseIdentifierStartingWithA"));
          const ids = lines(models);
          if (ids.length === 0)
            return setProblem(t("settings.providerKeyPanel.addAtLeastOneModel"));
          setProblem(null);
          addCustom.mutate(
            {
              id,
              name: name.trim() || id,
              base_url: baseUrl.trim(),
              protocol,
              key: value.trim(),
              models: ids.map((m) => ({ id: m, name: m })),
            },
            { onSuccess: onBack },
          );
        }}
      >
        <h3 className="font-medium">{t("settings.customProviderPanel.customProvider")}</h3>
        <p className="text-sm text-ink-muted">
          {t("settings.customProviderPanel.connectARelayASelf")}
        </p>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="cp-id">{t("settings.customProviderPanel.providerId")}</Label>
            <Input
              id="cp-id"
              value={id}
              placeholder={t("settings.customProviderPanel.acmeGateway")}
              onChange={(e) => setId(e.target.value)}
              className="font-mono"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="cp-name">{t("settings.customProviderPanel.displayName")}</Label>
            <Input id="cp-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="cp-url">{t("settings.customProviderPanel.baseUrl")}</Label>
            <Input
              id="cp-url"
              type="url"
              required
              value={baseUrl}
              placeholder={t("settings.customProviderPanel.httpsGatewayExampleV1")}
              onChange={(e) => setBaseUrl(e.target.value)}
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="cp-protocol">{t("settings.customProviderPanel.apiProtocol")}</Label>
            <Select value={protocol} onValueChange={(v) => setProtocol(v as ApiProtocol)}>
              <SelectTrigger id="cp-protocol">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="openai_chat">{t("web.settings.protocol.openaiChat")}</SelectItem>
                <SelectItem value="openai_responses">
                  {t("web.settings.protocol.openaiResponses")}
                </SelectItem>
                <SelectItem value="anthropic_messages">
                  {t("web.settings.protocol.anthropicMessages")}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="cp-key">{t("settings.customProviderPanel.apiKey")}</Label>
          <Input
            id="cp-key"
            type="password"
            autoComplete="off"
            value={value}
            placeholder={t("settings.customProviderPanel.enterYourApiKey")}
            onChange={(e) => setValue(e.target.value)}
            className="max-w-md font-mono"
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="cp-models">{t("settings.providerKeyPanel.models")}</Label>
          <textarea
            id="cp-models"
            rows={3}
            value={models}
            placeholder={t("settings.providerKeyPanel.modelId3")}
            onChange={(e) => setModels(e.target.value)}
            className="rounded-md border border-line bg-transparent px-3 py-2 font-mono text-sm"
          />
          <span className="text-xs text-ink-faint">
            {t("settings.providerKeyPanel.useTheIdTheProvider")}
          </span>
        </div>
        <Button
          type="submit"
          className="self-start"
          disabled={addCustom.isPending || !id || !baseUrl}
        >
          {t("settings.customProviderPanel.createProvider")}
        </Button>
        <Problem error={problem ?? addCustom.error} />
      </form>
    </div>
  );
}

function Ollama() {
  const host = useHost();
  const queries = useQueryClient();
  const k = hostKeys.detail("settings", "ollama");
  const read = useQuery({
    queryKey: k,
    queryFn: () => host.get<OllamaStatus>("/api/settings/ollama"),
  });
  const save = useMutation({
    mutationFn: (baseUrl: string) =>
      host.put<OllamaStatus>("/api/settings/ollama", { base_url: baseUrl }),
    onSuccess: (next) => queries.setQueryData(k, next),
  });
  const [url, setUrl] = useState<string | null>(null);
  const status = read.data;
  if (!status) return null;
  const typed = url ?? status.base_url;
  return (
    <Block title={t("settings.ollama.name")} about={t("settings.ollama.description")}>
      <div className="flex flex-wrap items-end gap-2">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="ollama-url">{t("settings.ollama.address")}</Label>
          <Input
            id="ollama-url"
            value={typed}
            onChange={(e) => setUrl(e.target.value)}
            className="w-72 font-mono"
          />
        </div>
        <Button
          variant="outline"
          disabled={save.isPending}
          onClick={() => save.mutate(typed.trim())}
        >
          {t("settings.ollama.check")}
        </Button>
      </div>
      <p className={status.reachable ? "text-sm text-ink-muted" : "text-sm text-decide"}>
        {!status.reachable
          ? t("settings.ollama.unreachable", { address: status.base_url })
          : status.models.length === 0
            ? t("settings.ollama.noModels")
            : tn("settings.ollama.models", status.models.length)}
      </p>
      <Problem error={save.error} />
    </Block>
  );
}

function Row({ provider, onOpen }: { provider: ProviderKeyStatus; onOpen: () => void }) {
  const { test, remove } = useProviders();
  const connected = isConnected(provider);
  const result = test.variables === provider.provider ? test.data : undefined;
  return (
    <li className="flex flex-col gap-1.5 px-4 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{provider.name}</span>
        {provider.custom && <Badge variant="secondary">{t("settings.providerKeys.custom")}</Badge>}
        {provider.source === "environment" && (
          <Badge variant="outline">{t("settings.providerKeys.environment")}</Badge>
        )}
        {connected && <KeyState valid={provider.key_valid} />}
        <span className="ml-auto flex gap-1">
          {connected ? (
            <>
              <Button
                size="sm"
                variant="ghost"
                disabled={test.isPending}
                onClick={() => test.mutate(provider.provider)}
              >
                {test.isPending && test.variables === provider.provider
                  ? t("settings.providerKeys.working")
                  : t("settings.providerKeys.testKey")}
              </Button>
              <Button size="sm" variant="ghost" onClick={onOpen}>
                {t("settings.providerKeyPanel.editName", { name: provider.name })}
              </Button>
              {provider.source === "settings" || provider.custom ? (
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-fault"
                  disabled={remove.isPending}
                  onClick={() => remove.mutate(provider)}
                >
                  {t("settings.providerKeys.disconnect")}
                </Button>
              ) : null}
            </>
          ) : (
            <Button
              size="sm"
              variant="outline"
              aria-label={t("settings.providerKeys.connect2", { name: provider.name })}
              onClick={onOpen}
            >
              {t("settings.providerKeys.connect")}
            </Button>
          )}
        </span>
      </div>
      <p className="text-xs text-ink-muted">
        {provider.source === "environment" && provider.hint
          ? t("settings.providerKeys.using", { env: provider.env_var, hint: provider.hint })
          : provider.description}
      </p>
      {result && (
        <p role="status" className={result.ok ? "text-xs text-done" : "text-xs text-fault"}>
          {result.ok
            ? t("settings.providerKeys.acceptedThisKey", { name: provider.name })
            : (result.message ?? t("settings.providerKeys.didNotAccept", { name: provider.name }))}
        </p>
      )}
    </li>
  );
}

/** Model providers: keys, base addresses, custom endpoints and Ollama. */
export function ProviderKeys() {
  const { list } = useProviders();
  const [open, setOpen] = useState<string | "custom" | null>(null);
  if (!list.data) return <Reading text={t("common.loading")} />;
  const opened = list.data.find((p) => p.provider === open);
  if (open === "custom") return <CustomPanel onBack={() => setOpen(null)} />;
  if (opened) return <KeyPanel provider={opened} onBack={() => setOpen(null)} />;
  const connected = list.data.filter(isConnected);
  const others = list.data.filter((p) => !isConnected(p));
  return (
    <div className="flex flex-col gap-6">
      <section
        aria-label={t("settings.providerKeys.connectedProviders")}
        className="flex flex-col gap-2"
      >
        <h3 className="text-sm font-medium">{t("settings.providerKeys.connectedProviders")}</h3>
        {connected.length === 0 ? (
          <p className="text-sm text-ink-muted">
            {t("settings.providerKeys.noConnectedProviders")}
          </p>
        ) : (
          <ul className="divide-y divide-line rounded-lg border border-line">
            {connected.map((p) => (
              <Row key={p.provider} provider={p} onOpen={() => setOpen(p.provider)} />
            ))}
          </ul>
        )}
      </section>
      <section
        aria-label={t("settings.providerKeys.popularProviders")}
        className="flex flex-col gap-2"
      >
        <h3 className="text-sm font-medium">{t("settings.providerKeys.popularProviders")}</h3>
        <ul className="divide-y divide-line rounded-lg border border-line">
          {others.map((p) => (
            <Row key={p.provider} provider={p} onOpen={() => setOpen(p.provider)} />
          ))}
          <li className="flex items-center gap-2 px-4 py-3">
            <span className="flex-1 text-sm text-ink-muted">
              {t("settings.providerKeys.addACustomProviderBy")}
            </span>
            <Button size="sm" variant="outline" onClick={() => setOpen("custom")}>
              {t("settings.providerKeys.connectACustomProvider")}
            </Button>
          </li>
        </ul>
      </section>
      <Ollama />
    </div>
  );
}
