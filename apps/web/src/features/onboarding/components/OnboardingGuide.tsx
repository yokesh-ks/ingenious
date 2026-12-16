import {
  CircleAlertIcon,
  CircleCheckIcon,
  CircleIcon,
  FolderOpenIcon,
  PlayIcon,
  RefreshCwIcon,
  XIcon,
} from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Prerequisite, PrerequisiteKind, Project, ProviderKeyStatus } from "@/api/types";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { notifyProjectOpened } from "@/features/session/hooks/use-project";
import { notifySessionsChanged } from "@/features/session/hooks/use-project-sessions";
import ProviderKeyPanel from "@/features/settings/components/ProviderKeyPanel";
import ProviderLogo from "@/features/settings/components/ProviderLogo";
import { type MessageKey, t } from "@/i18n";
import { tRich } from "@/i18n/rich";
import { navigate } from "@/lib/router";

const PREREQUISITE_NAMES: Record<PrerequisiteKind, MessageKey> = {
  git: "onboarding.prerequisite.git",
  sandbox: "onboarding.prerequisite.sandbox",
};

interface Setup {
  prerequisites: Prerequisite[];
  providers: ProviderKeyStatus[];
  projects: Project[];
}

/** What the first task still needs, in the order the guide's steps take them. */
export function missingForFirstTask(setup: Setup): string[] {
  const missing = setup.prerequisites
    .filter((p) => !p.ok)
    .map((p) => t(PREREQUISITE_NAMES[p.kind]).toLocaleLowerCase());
  if (!setup.providers.some((p) => p.source)) missing.push(t("onboarding.missing.provider"));
  if (setup.projects.length === 0) missing.push(t("onboarding.missing.project"));
  return missing;
}

function listed(items: string[]) {
  if (items.length <= 1) return items.join("");
  return t("common.listAnd", {
    items: items.slice(0, -1).join(t("common.listSeparator")),
    last: items[items.length - 1],
  });
}

/**
 * The first-run guide (PRD §6.2 Onboarding): checks this machine, adds a
 * model provider, opens a project and starts a first task, all on this page.
 * Renders `ready` instead when nothing is missing at first look, since that
 * is no first run, or when what is set up cannot be read.
 */
export default function OnboardingGuide({
  onDismiss,
  onStarted,
  ready,
}: {
  /** The user put the guide away. */
  onDismiss: () => void;
  /** The first task's session was started; the guide's work is done. */
  onStarted: () => void;
  ready: ReactNode;
}) {
  const [setup, setSetup] = useState<Setup | null>(null);
  const [firstRun, setFirstRun] = useState(false);
  const [unknown, setUnknown] = useState(false);

  useEffect(() => {
    let cancelled = false;
    Promise.all([api.prerequisites(), api.providerKeys(), api.recentProjects()]).then(
      ([prerequisites, providers, projects]) => {
        if (cancelled) return;
        const found = { prerequisites, providers, projects };
        setSetup(found);
        setFirstRun(missingForFirstTask(found).length > 0);
      },
      // Without the facts the guide has nothing to say; the page shows as usual.
      () => !cancelled && setUnknown(true),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  if (!firstRun) return setup || unknown ? ready : null;

  const missing = setup ? missingForFirstTask(setup) : [];
  const update = (change: Partial<Setup>) =>
    setSetup((current) => (current ? { ...current, ...change } : current));

  return (
    <main className="flex flex-1 justify-center overflow-y-auto px-4 py-8">
      <section aria-labelledby="onboarding-title" className="flex w-full max-w-2xl flex-col gap-6">
        <header className="flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <h2 id="onboarding-title" className="text-xl font-semibold">
              {t("onboarding.onboardingGuide.getReadyForYourFirst")}
            </h2>
            <p role="status" className="mt-1 text-sm text-muted-foreground">
              {setup === null
                ? t("onboarding.onboardingGuide.checkingWhatIsSetUp")
                : missing.length > 0
                  ? t("onboarding.onboardingGuide.stillNeeds", { missing: listed(missing) })
                  : t("onboarding.onboardingGuide.everythingIsReadyStartYour")}
            </p>
          </div>
          <Button type="button" size="sm" variant="ghost" onClick={onDismiss}>
            <XIcon /> {t("onboarding.onboardingGuide.dismissGuide")}
          </Button>
        </header>
        {setup && (
          <ol className="flex flex-col divide-y rounded-lg border">
            <PrerequisitesStep
              prerequisites={setup.prerequisites}
              onChecked={(prerequisites) => update({ prerequisites })}
            />
            <ProviderStep
              providers={setup.providers}
              onSaved={(status) =>
                update({
                  providers: setup.providers.map((p) =>
                    p.provider === status.provider ? status : p,
                  ),
                })
              }
            />
            <ProjectStep
              project={setup.projects[0] ?? null}
              onOpened={(project) =>
                update({
                  projects: [project, ...setup.projects.filter((p) => p.id !== project.id)],
                })
              }
            />
            <FirstTaskStep
              project={setup.projects[0] ?? null}
              hasProvider={setup.providers.some((p) => p.source)}
              onStarted={onStarted}
            />
          </ol>
        )}
      </section>
    </main>
  );
}

function Step({
  title,
  done,
  problem = false,
  children,
}: {
  title: string;
  done: boolean;
  /** Something is wrong, not just not done yet. */
  problem?: boolean;
  children: ReactNode;
}) {
  const state = done
    ? t("common.done")
    : problem
      ? t("onboarding.onboardingGuide.needsAttention")
      : t("onboarding.onboardingGuide.toDo");
  return (
    <li aria-label={title} className="flex gap-3 p-4">
      <span className="mt-0.5 shrink-0" role="img" aria-label={state}>
        {done ? (
          <CircleCheckIcon className="size-5 text-green-600" />
        ) : problem ? (
          <CircleAlertIcon className="size-5 text-destructive" />
        ) : (
          <CircleIcon className="size-5 text-muted-foreground" />
        )}
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-3">
        <h3 className="font-medium">{title}</h3>
        {children}
      </div>
    </li>
  );
}

function PrerequisitesStep({
  prerequisites,
  onChecked,
}: {
  prerequisites: Prerequisite[];
  onChecked: (prerequisites: Prerequisite[]) => void;
}) {
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const allMet = prerequisites.every((p) => p.ok);

  async function checkAgain() {
    setChecking(true);
    setError(null);
    try {
      onChecked(await api.prerequisites());
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setChecking(false);
    }
  }

  return (
    <Step title={t("onboarding.onboardingGuide.checkThisMachine")} done={allMet} problem={!allMet}>
      <ul className="flex flex-col gap-2 text-sm">
        {prerequisites.map((p) => (
          <li key={p.kind}>
            <span className="font-medium">{t(PREREQUISITE_NAMES[p.kind])}</span>
            {p.ok
              ? t("onboarding.onboardingGuide.colon")
              : t("onboarding.onboardingGuide.missingColon")}
            <span className={p.ok ? "text-muted-foreground" : "text-destructive"}>{p.detail}</span>
          </li>
        ))}
      </ul>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {!allMet && (
        <div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={checking}
            onClick={checkAgain}
          >
            <RefreshCwIcon /> {t("onboarding.onboardingGuide.checkAgain")}
          </Button>
        </div>
      )}
    </Step>
  );
}

function ProviderStep({
  providers,
  onSaved,
}: {
  providers: ProviderKeyStatus[];
  onSaved: (status: ProviderKeyStatus) => void;
}) {
  const [editing, setEditing] = useState<ProviderKeyStatus | null>(null);
  const connected = providers.filter((p) => p.source);
  // A custom provider needs more than a key; Settings has its own form.
  const offered = providers.filter((p) => !p.source && !p.custom);

  return (
    <Step title={t("onboarding.onboardingGuide.addAModelProvider")} done={connected.length > 0}>
      {connected.length > 0 ? (
        <p className="text-sm text-muted-foreground">
          {t("onboarding.onboardingGuide.connected", {
            value: connected.map((p) => p.name).join(", "),
          })}
        </p>
      ) : editing ? (
        <div className="@container/providers rounded-md border p-4">
          <ProviderKeyPanel
            key={editing.provider}
            provider={editing}
            onClose={() => setEditing(null)}
            onSaved={(status) => {
              setEditing(null);
              onSaved(status);
            }}
          />
        </div>
      ) : (
        <>
          <p className="text-sm text-muted-foreground">
            {t("onboarding.onboardingGuide.theAgentNeedsAModel")}
          </p>
          <ul
            aria-label={t("onboarding.onboardingGuide.providers")}
            className="flex flex-col gap-2"
          >
            {offered.map((p) => (
              <li key={p.provider} className="flex items-center gap-3">
                <ProviderLogo provider={p.provider} />
                <div className="min-w-0 flex-1">
                  <p className="text-sm font-medium">{p.name}</p>
                  <p className="truncate text-xs text-muted-foreground">{p.description}</p>
                </div>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  aria-label={t("onboarding.onboardingGuide.connect", { name: p.name })}
                  onClick={() => setEditing(p)}
                >
                  {t("onboarding.onboardingGuide.connect2")}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </Step>
  );
}

function ProjectStep({
  project,
  onOpened,
}: {
  project: Project | null;
  onOpened: (project: Project) => void;
}) {
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function open(folder: () => Promise<string | null>) {
    setBusy(true);
    setError(null);
    try {
      const chosen = await folder();
      if (chosen === null) return;
      const opened = await api.openProject(chosen);
      notifyProjectOpened(opened);
      onOpened(opened);
      setPath("");
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  }

  function openTyped(event: FormEvent) {
    event.preventDefault();
    const typed = path.trim();
    if (typed) open(async () => typed);
  }

  return (
    <Step title={t("onboarding.onboardingGuide.openAProject")} done={project !== null}>
      {project ? (
        <p className="text-sm text-muted-foreground">
          {tRich(
            "onboarding.onboardingGuide.firstTaskRunsIn",
            { name: (chunk) => <span className="font-medium text-foreground">{chunk}</span> },
            { name: project.name, path: project.path },
          )}
        </p>
      ) : (
        <p className="text-sm text-muted-foreground">
          {t("onboarding.onboardingGuide.aProjectIsAFolder")}
        </p>
      )}
      <form onSubmit={openTyped} className="flex flex-wrap gap-2">
        <Button
          type="button"
          size="sm"
          variant={project ? "ghost" : "outline"}
          disabled={busy}
          onClick={() => open(async () => (await api.pickFolder()).path)}
        >
          <FolderOpenIcon />{" "}
          {project
            ? t("onboarding.onboardingGuide.chooseAnotherFolder")
            : t("onboarding.onboardingGuide.chooseAFolder")}
        </Button>
        <Input
          aria-label={t("onboarding.onboardingGuide.folderPath")}
          placeholder={t("onboarding.onboardingGuide.orTypeAFolderS")}
          className="h-8 min-w-48 flex-1"
          value={path}
          onChange={(e) => setPath(e.target.value)}
        />
        <Button type="submit" size="sm" variant="outline" disabled={busy || !path.trim()}>
          {t("common.open")}
        </Button>
      </form>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </Step>
  );
}

function FirstTaskStep({
  project,
  hasProvider,
  onStarted,
}: {
  project: Project | null;
  hasProvider: boolean;
  onStarted: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const waitingFor = [
    !hasProvider && t("onboarding.onboardingGuide.aModelProvider"),
    !project && t("onboarding.onboardingGuide.aProject"),
  ].filter((item): item is string => typeof item === "string");

  async function start() {
    if (!project) return;
    setBusy(true);
    setError(null);
    try {
      const created = await api.createSession(project.id);
      notifySessionsChanged(project.id);
      onStarted();
      navigate(`/projects/${project.id}/sessions/${created.id}`);
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  }

  return (
    <Step title={t("onboarding.onboardingGuide.runAFirstTask")} done={false}>
      <p className="text-sm text-muted-foreground">
        {waitingFor.length > 0
          ? t("onboarding.onboardingGuide.addFirst", { missing: listed(waitingFor) })
          : t("onboarding.onboardingGuide.startASessionAndAsk")}
      </p>
      <div>
        <Button type="button" size="sm" disabled={busy || waitingFor.length > 0} onClick={start}>
          <PlayIcon /> {t("onboarding.onboardingGuide.startTheFirstTask")}
        </Button>
      </div>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </Step>
  );
}
