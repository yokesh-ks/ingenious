import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { Switch } from "@/components/ui/switch";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import type { CheckpointRetention, ExecutionBackend, Project } from "@/protocol";
import { Block, Problem, Reading, Saved } from "./parts";

const enc = encodeURIComponent;

function Execution({ project }: { project: Project }) {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.detail("execution", project.id);
  const read = useQuery({
    queryKey: key,
    queryFn: () => host.get<ExecutionBackend>(`/api/repositories/${enc(project.id)}/execution`),
  });
  const save = useMutation({
    mutationFn: (image: string | null) =>
      host.put<ExecutionBackend>(`/api/repositories/${enc(project.id)}/execution`, {
        docker_image: image,
      }),
    onSuccess: (next) => queries.setQueryData(key, next),
  });
  const [where, setWhere] = useState<"local" | "docker" | null>(null);
  const [image, setImage] = useState<string | null>(null);
  if (!read.data) return <Reading text={t("settings.execution.reading")} />;
  const docker = where ?? (read.data.docker_image ? "docker" : "local");
  const typed = image ?? read.data.docker_image ?? "";
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-1 text-sm font-medium">
        {t("settings.execution.label", { name: project.name })}
      </legend>
      <RadioGroup value={docker} onValueChange={(v) => setWhere(v as "local" | "docker")}>
        <div className="flex items-center gap-2">
          <RadioGroupItem id={`${project.id}-local`} value="local" />
          <Label htmlFor={`${project.id}-local`} className="font-normal">
            {t("settings.execution.local")}
          </Label>
        </div>
        <div className="flex items-center gap-2">
          <RadioGroupItem id={`${project.id}-docker`} value="docker" />
          <Label htmlFor={`${project.id}-docker`} className="font-normal">
            {t("settings.execution.docker")}
          </Label>
        </div>
      </RadioGroup>
      {docker === "docker" && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${project.id}-image`}>{t("settings.execution.image")}</Label>
          <Input
            id={`${project.id}-image`}
            value={typed}
            placeholder={t("web.settings.imageExample")}
            onChange={(e) => setImage(e.target.value)}
            className="max-w-xs font-mono"
          />
          {!read.data.docker_available && (
            <p className="text-sm text-decide">{t("settings.execution.noDocker")}</p>
          )}
          <p className="text-xs text-ink-faint">{t("settings.execution.hint")}</p>
        </div>
      )}
      <div className="flex items-center gap-2">
        <Button
          size="sm"
          disabled={save.isPending || (docker === "docker" && !typed.trim())}
          onClick={() => save.mutate(docker === "docker" ? typed.trim() : null)}
        >
          {t("settings.execution.save")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.sessionDefaultsForm.saved")} />
      </div>
      <Problem error={save.error} />
    </fieldset>
  );
}

function Repositories() {
  const host = useHost();
  const queries = useQueryClient();
  const list = useQuery({
    queryKey: hostKeys.list("repositories", { all: true }),
    queryFn: () => host.get<Project[]>("/api/repositories?all=true"),
  });
  const network = useMutation({
    mutationFn: ({ id, allow }: { id: string; allow: boolean }) =>
      host.put<Project>(`/api/repositories/${enc(id)}/network`, { allow }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: hostKeys.all("repositories") }),
  });
  if (!list.data) return <Reading text={t("settings.projectsSection.loadingProjects")} />;
  if (list.data.length === 0)
    return <p className="text-sm text-ink-muted">{t("settings.projectsSection.noProjectsYet")}</p>;
  return (
    <ul aria-label={t("common.projects")} className="flex flex-col gap-3">
      {list.data.map((p) => (
        <li key={p.id} className="flex flex-col gap-3 rounded-lg border border-line p-4">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <span className="font-medium">{p.name}</span>
            <span className="font-mono text-xs text-ink-muted">{p.path}</span>
            {p.missing && (
              <span className="text-xs text-fault">
                {t("settings.projectsSection.folderMissing")}
              </span>
            )}
            <span className="text-xs text-ink-faint">
              {t("settings.projectsSection.lastOpened", { value: relative(p.last_opened_at) })}
            </span>
            <Link
              to="/repositories/$id"
              params={{ id: p.id }}
              className="ml-auto text-sm text-cobalt underline-offset-2 hover:underline"
            >
              {t("common.open")}
            </Link>
          </div>
          <div className="flex items-center gap-2">
            <Switch
              id={`net-${p.id}`}
              checked={p.allow_network}
              aria-label={t("settings.projectsSection.allowNetworkAccessIn", { name: p.name })}
              onCheckedChange={(allow) => network.mutate({ id: p.id, allow })}
            />
            <Label htmlFor={`net-${p.id}`} className="font-normal">
              {t("settings.projectsSection.allowNetwork")}
            </Label>
          </div>
          {!p.missing && <Execution project={p} />}
        </li>
      ))}
    </ul>
  );
}

/** A retention field's text: blank is no limit, otherwise a whole number. */
export function whole(text: string): number | null | "bad" {
  const trimmed = text.trim();
  if (!trimmed) return 0;
  return /^\d+$/.test(trimmed) ? Number(trimmed) : "bad";
}

const show = (n: number) => (n === 0 ? "" : String(n));

function Checkpoints() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.detail("settings", "checkpoints");
  const read = useQuery({
    queryKey: key,
    queryFn: () => host.get<CheckpointRetention>("/api/settings/checkpoints"),
  });
  const save = useMutation({
    mutationFn: (body: CheckpointRetention) =>
      host.put<CheckpointRetention>("/api/settings/checkpoints", body),
    onSuccess: (next) => queries.setQueryData(key, next),
  });
  const [days, setDays] = useState<string | null>(null);
  const [count, setCount] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  if (!read.data) return <Reading text={t("common.loading")} />;
  const d = days ?? show(read.data.days);
  const c = count ?? show(read.data.count);
  return (
    <Block title={t("settings.checkpoints.title")} about={t("settings.checkpoints.description")}>
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          const [dd, cc] = [whole(d), whole(c)];
          if (dd === "bad" || cc === "bad" || dd === null || cc === null)
            return setProblem(t("settings.checkpoints.whole"));
          setProblem(null);
          save.mutate({ days: dd, count: cc });
        }}
      >
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="cp-days">{t("settings.checkpoints.days")}</Label>
          <Input
            id="cp-days"
            inputMode="numeric"
            placeholder={t("settings.checkpoints.noLimit")}
            value={d}
            onChange={(e) => setDays(e.target.value)}
            className="w-32"
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="cp-count">{t("settings.checkpoints.count")}</Label>
          <Input
            id="cp-count"
            inputMode="numeric"
            placeholder={t("settings.checkpoints.noLimit")}
            value={c}
            onChange={(e) => setCount(e.target.value)}
            className="w-32"
          />
        </div>
        <Button type="submit" disabled={save.isPending}>
          {t("settings.checkpoints.save")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.checkpoints.saved")} />
      </form>
      <Problem error={problem ?? save.error} />
    </Block>
  );
}

export function Projects() {
  return (
    <div className="flex flex-col gap-6">
      <Repositories />
      <Checkpoints />
    </div>
  );
}
