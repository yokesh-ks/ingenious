import { Link } from "@tanstack/react-router";
import { Check, CircleDashed, Loader, Minus, Pause, X } from "lucide-react";
import { useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import type { GalleryPlaybook, PlaybookCheck, PlaybookRun, Project } from "@/protocol";
import { useRepositories } from "../onboarding/api";
import { isLive, keyOf, matches, progress, useGallery, useRuns, useValidate } from "./api";

const RUN_STATE: Record<string, [() => string, string]> = {
  running: [() => t("playbooks.run.state.running"), "bg-cobalt-wash text-cobalt"],
  waiting: [() => t("playbooks.run.state.waiting"), "bg-decide-wash text-decide"],
  done: [() => t("playbooks.run.state.done"), "bg-done-wash text-done"],
  failed: [() => t("playbooks.run.state.failed"), "bg-fault-wash text-fault"],
};
export const runState = (status: string): [string, string] => {
  const [label, tone] = RUN_STATE[status] ?? [
    () => t("playbooks.run.state.paused"),
    "bg-surface-sunken text-ink-muted",
  ];
  return [label(), tone];
};

export function stepLabel(status: string): string {
  switch (status) {
    case "running":
    case "approved":
      return t("playbooks.step.state.running");
    case "waiting":
      return t("playbooks.step.state.waiting");
    case "done":
      return t("playbooks.step.state.done");
    case "skipped":
      return t("playbooks.step.state.skipped");
    case "failed":
      return t("playbooks.step.state.failed");
    default:
      return t("playbooks.step.state.pending");
  }
}

function StepIcon({ status }: { status: string }) {
  const props = { "aria-hidden": true, className: "size-3.5 shrink-0" };
  switch (status) {
    case "done":
      return <Check {...props} className={cn(props.className, "text-done")} />;
    case "running":
    case "approved":
      return <Loader {...props} className={cn(props.className, "animate-spin text-cobalt")} />;
    case "waiting":
      return <Pause {...props} className={cn(props.className, "text-decide")} />;
    case "skipped":
      return <Minus {...props} className={cn(props.className, "text-ink-faint")} />;
    case "failed":
      return <X {...props} className={cn(props.className, "text-fault")} />;
    default:
      return <CircleDashed {...props} className={cn(props.className, "text-ink-faint")} />;
  }
}

function RepoField({
  id,
  projects,
  value,
  onChange,
}: {
  id: string;
  projects: Project[];
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>{t("playbooks.repository")}</Label>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="w-56">
          <SelectValue placeholder={t("web.playbooks.pickRepository")} />
        </SelectTrigger>
        <SelectContent>
          {projects.map((p) => (
            <SelectItem key={p.id} value={p.id}>
              {p.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

function StartRun({
  entry,
  projects,
  onDone,
}: {
  entry: GalleryPlaybook;
  projects: Project[];
  onDone: () => void;
}) {
  const { start } = useRuns();
  const [project, setProject] = useState(projects[0]?.id ?? "");
  if (projects.length === 0)
    return <p className="text-sm text-ink-muted">{t("playbooks.noRepositories")}</p>;
  return (
    <form
      aria-label={t("playbooks.start")}
      className="flex flex-wrap items-end gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!project) return;
        start.mutate(
          {
            project_id: project,
            name: entry.playbook.name,
            text: null,
            package_id: entry.package_id,
          },
          { onSuccess: onDone },
        );
      }}
    >
      <RepoField
        id={`run-${keyOf(entry)}`}
        projects={projects}
        value={project}
        onChange={setProject}
      />
      <Button type="submit" disabled={start.isPending || !project}>
        {t("playbooks.start")}
      </Button>
      <Button type="button" variant="ghost" onClick={onDone}>
        {t("common.cancel")}
      </Button>
      {start.error && (
        <p role="alert" className="w-full text-sm text-fault">
          {start.error.message}
        </p>
      )}
    </form>
  );
}

function Gallery({ playbooks, projects }: { playbooks: GalleryPlaybook[]; projects: Project[] }) {
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const tags = useMemo(
    () => [...new Set(playbooks.flatMap((p) => p.playbook.tags))].toSorted(),
    [playbooks],
  );
  const shown = playbooks.filter(
    (p) => matches(p, query) && (tag === null || p.playbook.tags.includes(tag)),
  );
  return (
    <section aria-labelledby="gallery-title" className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <h2 id="gallery-title" className="flex-1 font-medium">
          {t("playbooks.gallery")}
        </h2>
        <Input
          type="search"
          aria-label={t("playbooks.search")}
          placeholder={t("playbooks.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="h-8 w-64"
        />
      </div>
      {tags.length > 0 && (
        <div role="group" aria-label={t("web.playbooks.tags")} className="flex flex-wrap gap-1.5">
          {tags.map((x) => (
            <Button
              key={x}
              size="xs"
              variant={tag === x ? "default" : "outline"}
              aria-pressed={tag === x}
              onClick={() => setTag(tag === x ? null : x)}
            >
              {x}
            </Button>
          ))}
        </div>
      )}
      {shown.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("playbooks.noMatch")}</p>
      ) : (
        <ul className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
          {shown.map((entry) => {
            const key = keyOf(entry);
            const risky = entry.playbook.steps.filter((s) => s.risky).length;
            return (
              <li key={key}>
                <Card className="h-full">
                  <CardHeader>
                    <div className="flex items-start gap-2">
                      <CardTitle className="flex-1 text-base">{entry.playbook.title}</CardTitle>
                      <Badge variant="secondary">
                        {entry.package_name ?? t("playbooks.bundled")}
                      </Badge>
                    </div>
                    <CardDescription>{entry.playbook.description}</CardDescription>
                  </CardHeader>
                  <CardContent className="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                    <span>{tn("playbooks.steps", entry.playbook.steps.length)}</span>
                    {risky > 0 && (
                      <span className="text-decide">{tn("playbooks.riskySteps", risky)}</span>
                    )}
                    {entry.playbook.tags.map((x) => (
                      <Badge key={x} variant="outline">
                        {x}
                      </Badge>
                    ))}
                  </CardContent>
                  <CardFooter>
                    {open === key ? (
                      <StartRun entry={entry} projects={projects} onDone={() => setOpen(null)} />
                    ) : (
                      <Button
                        variant="outline"
                        aria-label={t("web.playbooks.runNamed", { title: entry.playbook.title })}
                        onClick={() => setOpen(key)}
                      >
                        {t("playbooks.run")}
                      </Button>
                    )}
                  </CardFooter>
                </Card>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

/** A playbook written or pasted by hand: checked by the host before it may run. */
function Custom({ projects }: { projects: Project[] }) {
  const validate = useValidate();
  const { start } = useRuns();
  const [text, setText] = useState("");
  const [picked, setProject] = useState("");
  // The repositories may arrive after the form first draws.
  const project = picked || projects[0]?.id || "";
  const [checked, setChecked] = useState<{ text: string; result: PlaybookCheck } | null>(null);
  const current = checked?.text === text ? checked.result : null;
  const ok = current?.playbook && current.problems.length === 0;
  return (
    <section
      aria-labelledby="custom-title"
      className="flex flex-col gap-3 rounded-lg border border-line p-4"
    >
      <h2 id="custom-title" className="font-medium">
        {t("web.playbooks.custom")}
      </h2>
      <p className="text-sm text-ink-muted">{t("web.playbooks.customAbout")}</p>
      <Textarea
        aria-label={t("web.playbooks.text")}
        rows={8}
        className="font-mono text-xs"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      {current && current.problems.length > 0 && (
        <ul
          role="alert"
          aria-label={t("web.playbooks.problems")}
          className="flex flex-col gap-0.5 text-sm text-fault"
        >
          {current.problems.map((p) => (
            <li key={`${p.line}:${p.message}`}>
              {t("web.playbooks.problem", { line: String(p.line), message: p.message })}
            </li>
          ))}
        </ul>
      )}
      {ok && current.playbook && (
        <p role="status" className="text-sm text-done">
          {t("web.playbooks.valid", {
            title: current.playbook.title,
            steps: tn("playbooks.steps", current.playbook.steps.length),
          })}
        </p>
      )}
      <div className="flex flex-wrap items-end gap-2">
        {projects.length > 0 && (
          <RepoField id="custom-repo" projects={projects} value={project} onChange={setProject} />
        )}
        <Button
          variant="outline"
          disabled={!text.trim() || validate.isPending}
          onClick={() =>
            validate.mutate(text, { onSuccess: (result) => setChecked({ text, result }) })
          }
        >
          {t("web.playbooks.check")}
        </Button>
        <Button
          disabled={!ok || !project || start.isPending}
          onClick={() =>
            start.mutate(
              { project_id: project, name: null, text, package_id: null },
              { onSuccess: () => setText("") },
            )
          }
        >
          {t("playbooks.start")}
        </Button>
      </div>
      {(validate.error ?? start.error) && (
        <p role="alert" className="text-sm text-fault">
          {(validate.error ?? start.error)?.message}
        </p>
      )}
    </section>
  );
}

function RunCard({ run, repository }: { run: PlaybookRun; repository?: string }) {
  const { act } = useRuns();
  const [label, tone] = runState(run.status);
  const [current, total] = progress(run);
  const waiting = run.status === "waiting";
  const waitingStep = run.steps[Math.max(run.current_step, 0)]?.title ?? "";
  const busy = act.isPending;
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-medium">{run.title}</span>
        <span className={cn("rounded px-1.5 py-0.5 text-xs font-medium", tone)}>{label}</span>
        {repository && <span className="text-xs text-ink-muted">{repository}</span>}
        <span className="text-xs text-ink-muted">
          {t("playbooks.progress", { current: String(current), total: String(total) })}
        </span>
        <span className="ml-auto text-xs text-ink-faint">{relative(run.updated_at)}</span>
      </div>
      <ol aria-label={run.title} className="flex flex-col gap-1">
        {run.steps.map((step, i) => (
          // oxlint-disable-next-line no-array-index-key -- steps have no id and never reorder
          <li key={`${i}-${step.title}`} className="flex items-center gap-2 text-sm">
            <StepIcon status={step.status} />
            <span className={cn("flex-1", step.status === "pending" && "text-ink-muted")}>
              {step.title}
            </span>
            {step.risky && (
              <Badge variant="outline" className="text-decide">
                {t("playbooks.step.risky")}
              </Badge>
            )}
            <span className="text-xs text-ink-faint">{stepLabel(step.status)}</span>
          </li>
        ))}
      </ol>
      {waiting && (
        <p className="rounded-md bg-decide-wash px-3 py-2 text-sm">
          {t("playbooks.waiting", { step: waitingStep })}
        </p>
      )}
      {run.error && <p className="text-sm text-fault">{run.error}</p>}
      <div className="flex flex-wrap items-center gap-2">
        {waiting && (
          <>
            <Button
              size="sm"
              disabled={busy}
              onClick={() => act.mutate({ id: run.id, action: "approve" })}
            >
              {t("playbooks.approve")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() => act.mutate({ id: run.id, action: "skip" })}
            >
              {t("playbooks.skip")}
            </Button>
          </>
        )}
        {isLive(run) && (
          <Button
            size="sm"
            variant="ghost"
            disabled={busy}
            onClick={() => act.mutate({ id: run.id, action: "stop" })}
          >
            {t("playbooks.stop")}
          </Button>
        )}
        {run.resumable && (
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => act.mutate({ id: run.id, action: "resume" })}
          >
            {t("playbooks.resume")}
          </Button>
        )}
        {run.session_id && (
          <Link
            to="/repositories/$id/sessions/$sessionId"
            params={{ id: run.project_id, sessionId: run.session_id }}
            className="text-sm text-cobalt underline-offset-2 hover:underline"
          >
            {t("playbooks.openSession")}
          </Link>
        )}
      </div>
      {act.error && (
        <p role="alert" className="text-sm text-fault">
          {act.error.message}
        </p>
      )}
    </li>
  );
}

/** Browse playbooks, run one in a repository, and approve its risky steps as it goes. */
export function PlaybooksPage() {
  const gallery = useGallery();
  const { list } = useRuns();
  const repos = useRepositories();
  const projects = (repos.data ?? []).filter((p) => !p.missing);
  const runs = list.data ?? [];
  return (
    <div className="flex h-full min-h-0 flex-col overflow-y-auto">
      <div className="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-6">
        <header className="flex flex-col gap-1">
          <h1 className="text-xl font-medium">{t("playbooks.title")}</h1>
          <p className="text-sm text-ink-muted">{t("playbooks.about")}</p>
        </header>
        {gallery.error ? (
          <p role="alert" className="text-sm text-fault">
            {gallery.error.message}
          </p>
        ) : gallery.data ? (
          <Gallery playbooks={gallery.data} projects={projects} />
        ) : (
          <p role="status" className="text-sm text-ink-muted">
            {t("common.loading")}
          </p>
        )}
        <Custom projects={projects} />
        <section aria-labelledby="runs-title" className="flex flex-col gap-3">
          <h2 id="runs-title" className="font-medium">
            {t("playbooks.runs")}
          </h2>
          {list.isPending ? (
            <p role="status" className="text-sm text-ink-muted">
              {t("common.loading")}
            </p>
          ) : runs.length === 0 ? (
            <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
              {t("playbooks.empty")}
            </p>
          ) : (
            <ul aria-label={t("playbooks.runs")} className="flex flex-col gap-3">
              {runs.map((r) => (
                <RunCard
                  key={r.id}
                  run={r}
                  repository={projects.find((p) => p.id === r.project_id)?.name}
                />
              ))}
            </ul>
          )}
        </section>
      </div>
    </div>
  );
}
