import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Spinner } from "@/components/ui/spinner";
import { relative, t, tn } from "@/i18n";
import type { Project, SecuritySimulation } from "@/protocol";
import { useRepositories } from "../onboarding/api";
import { isLiveSimulation, shortName, useSimulations } from "./api";
import { simulationStateLabel } from "./labels";
import { RepoPick, StateBadge } from "./scans";

function Request({ projects }: { projects: Project[] }) {
  const { scenarios, request } = useSimulations();
  const [project, setProject] = useState(projects[0]?.id ?? "");
  const [chosen, setChosen] = useState<string[]>([]);
  if (projects.length === 0)
    return <p className="text-sm text-ink-muted">{t("security.scan.noRepositories")}</p>;
  return (
    <form
      aria-label={t("security.simulation.request")}
      className="flex flex-col gap-3 rounded-lg border border-line p-4"
      onSubmit={(e) => {
        e.preventDefault();
        request.mutate(
          { project_id: project, scenarios: chosen },
          { onSuccess: () => setChosen([]) },
        );
      }}
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="sim-repo">{t("security.scan.repository")}</Label>
        <RepoPick id="sim-repo" projects={projects} value={project} onChange={setProject} />
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">{t("security.simulation.scenarios")}</legend>
        {(scenarios.data ?? []).map((s) => (
          <div key={s.id} className="flex items-start gap-2">
            <Checkbox
              id={`scenario-${s.id}`}
              checked={chosen.includes(s.id)}
              onCheckedChange={(on) =>
                setChosen(on ? [...chosen, s.id] : chosen.filter((c) => c !== s.id))
              }
            />
            <Label htmlFor={`scenario-${s.id}`} className="flex flex-col items-start gap-0.5">
              {s.title}
              <span className="text-xs font-normal text-ink-muted">{s.brief}</span>
            </Label>
          </div>
        ))}
      </fieldset>
      <Button
        type="submit"
        className="self-start"
        disabled={request.isPending || !project || chosen.length === 0}
      >
        {t("security.simulation.request")}
      </Button>
      <p className="text-xs text-ink-faint">{t("security.simulation.approveNote")}</p>
      {request.error && (
        <p role="alert" className="text-sm text-fault">
          {request.error.message}
        </p>
      )}
    </form>
  );
}

function SimulationRow({ simulation }: { simulation: SecuritySimulation }) {
  const { decide, scenarios } = useSimulations();
  const names = simulation.scenarios.map(
    (id) => scenarios.data?.find((s) => s.id === id)?.title ?? id,
  );
  return (
    <li className="flex flex-col gap-2 rounded-md border border-line px-3 py-2">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="font-medium">{shortName(simulation.repo)}</span>
        <StateBadge state={simulation.state} label={simulationStateLabel(simulation.state)} />
        {isLiveSimulation(simulation) && simulation.state === "running" && (
          <Spinner className="size-3.5" aria-hidden />
        )}
        {simulation.state === "done" && (
          <span className="text-sm text-ink-muted">
            {tn("security.simulation.threats", simulation.threats)}
          </span>
        )}
        <span className="ml-auto text-xs text-ink-faint">
          {t("security.simulation.requested", { when: relative(simulation.requested_at) })}
        </span>
      </div>
      <p className="text-sm text-ink-muted">{names.join(", ")}</p>
      {simulation.error && <p className="text-sm text-fault">{simulation.error}</p>}
      <div className="flex flex-wrap items-center gap-2">
        {simulation.state === "pending" && (
          <>
            <Button
              size="sm"
              disabled={decide.isPending}
              onClick={() => decide.mutate({ id: simulation.id, verb: "approve" })}
            >
              {t("security.simulation.approve")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={decide.isPending}
              onClick={() => decide.mutate({ id: simulation.id, verb: "reject" })}
            >
              {t("security.simulation.reject")}
            </Button>
          </>
        )}
        {simulation.session_id && (
          <Link
            to="/repositories/$id/sessions/$sessionId"
            params={{ id: simulation.project_id, sessionId: simulation.session_id }}
            className="text-sm text-cobalt underline-offset-2 hover:underline"
          >
            {t("security.sessions.open")}
          </Link>
        )}
      </div>
    </li>
  );
}

/** Ask for adversarial simulations, approve or reject them, and follow them as they run. */
export function RedTeaming() {
  const { list } = useSimulations();
  const repos = useRepositories();
  const projects = (repos.data ?? []).filter((p) => !p.missing);
  const all = list.data ?? [];
  return (
    <div className="flex flex-col gap-4">
      {repos.data && <Request projects={projects} />}
      {list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("common.loading")}
        </p>
      ) : all.length === 0 ? (
        <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
          {t("security.empty.redTeaming")}
        </p>
      ) : (
        <ul aria-label={t("security.section.redTeaming")} className="flex flex-col gap-2">
          {all.map((s) => (
            <SimulationRow key={s.id} simulation={s} />
          ))}
        </ul>
      )}
    </div>
  );
}
