import { RefreshCw, Trash2 } from "lucide-react";
import { useState } from "react";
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
import { relative, t, tn } from "@/i18n";
import type { Project, SecurityConnection, SecurityProvider } from "@/protocol";
import { useRepositories } from "../onboarding/api";
import { isSyncing, shortName, useConnections } from "./api";
import { connectionStatusLabel } from "./labels";
import { RepoPick, StateBadge } from "./scans";

function Add({ projects, providers }: { projects: Project[]; providers: SecurityProvider[] }) {
  const { add } = useConnections();
  const [provider, setProvider] = useState(providers[0]?.id ?? "");
  const [project, setProject] = useState(projects[0]?.id ?? "");
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [key, setKey] = useState("");
  const chosen = providers.find((p) => p.id === provider);
  if (projects.length === 0)
    return <p className="text-sm text-ink-muted">{t("security.scan.noRepositories")}</p>;
  return (
    <form
      aria-label={t("security.connection.add")}
      className="flex flex-wrap items-end gap-3 rounded-lg border border-line p-4"
      onSubmit={(e) => {
        e.preventDefault();
        add.mutate(
          {
            provider,
            project_id: project,
            name: name.trim() || null,
            url: url.trim() || null,
            api_key: key.trim() || null,
          },
          {
            onSuccess: () => {
              setName("");
              setUrl("");
              setKey("");
            },
          },
        );
      }}
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="conn-provider">{t("security.connection.provider")}</Label>
        <Select value={provider} onValueChange={setProvider}>
          <SelectTrigger id="conn-provider" className="w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {providers.map((p) => (
              <SelectItem key={p.id} value={p.id}>
                {p.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="conn-repo">{t("security.scan.repository")}</Label>
        <RepoPick id="conn-repo" projects={projects} value={project} onChange={setProject} />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="conn-name">{t("security.connection.name")}</Label>
        <Input
          id="conn-name"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={chosen?.name}
          className="w-40"
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="conn-url">{t("security.connection.url")}</Label>
        <Input
          id="conn-url"
          type="url"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          placeholder={chosen?.default_url}
          className="w-56"
        />
      </div>
      {chosen?.auth === "api_key" && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="conn-key">{t("security.connection.apiKey")}</Label>
          <Input
            id="conn-key"
            type="password"
            autoComplete="off"
            value={key}
            onChange={(e) => setKey(e.target.value)}
            className="w-56"
          />
        </div>
      )}
      <Button
        type="submit"
        disabled={
          add.isPending || !provider || !project || (chosen?.auth === "api_key" && !key.trim())
        }
      >
        {t("security.connection.add")}
      </Button>
      {add.error && (
        <p role="alert" className="w-full text-sm text-fault">
          {add.error.message}
        </p>
      )}
    </form>
  );
}

function Row({
  connection,
  provider,
}: {
  connection: SecurityConnection;
  provider?: SecurityProvider;
}) {
  const { sync, remove } = useConnections();
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border border-line px-3 py-2">
      <span className="font-medium">{connection.name}</span>
      <span className="text-xs text-ink-muted">{provider?.name ?? connection.provider}</span>
      <StateBadge state={connection.status} label={connectionStatusLabel(connection.status)} />
      <span className="text-xs text-ink-muted">
        {connection.last_sync_at === null
          ? t("security.connection.neverSynced")
          : t("security.connection.lastSync", { when: relative(connection.last_sync_at) })}
      </span>
      <span className="text-xs text-ink-muted">
        {tn("security.scan.findings", connection.findings)}
      </span>
      {connection.rate_limit !== null && connection.rate_remaining !== null && (
        <span className="text-xs text-ink-muted">
          {t("security.connection.rate", {
            left: String(connection.rate_remaining),
            limit: String(connection.rate_limit),
          })}
        </span>
      )}
      {connection.key_hint && (
        <span className="text-xs text-ink-faint">
          {t("security.connection.keyHint", { hint: connection.key_hint })}
        </span>
      )}
      <span className="ml-auto flex gap-1">
        <Button
          size="sm"
          variant="ghost"
          className="gap-1.5"
          disabled={isSyncing(connection) || sync.isPending}
          onClick={() => sync.mutate(connection.id)}
        >
          <RefreshCw aria-hidden />
          {t("security.connection.sync")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          className="gap-1.5 text-fault"
          disabled={remove.isPending}
          onClick={() => {
            if (window.confirm(t("web.security.removeConfirm", { name: connection.name })))
              remove.mutate(connection.id);
          }}
        >
          <Trash2 aria-hidden />
          {t("security.connection.remove")}
        </Button>
      </span>
      <span className="w-full text-xs text-ink-faint">{shortName(connection.project_id)}</span>
      {connection.last_error && (
        <p className="w-full text-sm text-fault">{connection.last_error}</p>
      )}
    </li>
  );
}

/** External scanners whose findings join the Hub, with sync and removal. */
export function Connections() {
  const { list, providers } = useConnections();
  const repos = useRepositories();
  const projects = (repos.data ?? []).filter((p) => !p.missing);
  const all = list.data ?? [];
  return (
    <div className="flex flex-col gap-4">
      {repos.data && providers.data && <Add projects={projects} providers={providers.data} />}
      {list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("common.loading")}
        </p>
      ) : all.length === 0 ? (
        <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
          {t("security.empty.connections")}
        </p>
      ) : (
        <ul aria-label={t("security.section.connections")} className="flex flex-col gap-2">
          {all.map((c) => (
            <Row
              key={c.id}
              connection={c}
              provider={providers.data?.find((p) => p.id === c.provider)}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
