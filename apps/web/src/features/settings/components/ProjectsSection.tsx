import { formatDistanceToNow } from "date-fns";
import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Project } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import ProjectRemoteForm from "@/features/remote/components/ProjectRemoteForm";
import { t } from "@/i18n";
import { navigate } from "@/lib/router";

/** Every project the user has opened, with its path and when it was last
 * opened (PRD §6.2 Settings). A project whose folder was deleted from disk is
 * marked, not hidden. Each can be pointed at another machine (PRD §6.2
 * Remote execution). */
export default function ProjectsSection() {
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.allProjects().then(
      (found) => !cancelled && setProjects(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const setNetwork = (id: string, allow: boolean) => {
    setSaveError(null);
    api.setProjectNetwork(id, allow).then(
      (saved) => setProjects((all) => (all ?? []).map((p) => (p.id === id ? saved : p))),
      (err: Error) => setSaveError(err.message),
    );
  };

  if (error) return <p className="text-sm text-destructive">{error}</p>;
  if (!projects)
    return (
      <p className="text-sm text-muted-foreground">
        {t("settings.projectsSection.loadingProjects")}
      </p>
    );
  if (projects.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">{t("settings.projectsSection.noProjectsYet")}</p>
    );
  }

  return (
    <>
      {saveError && (
        <p role="alert" className="text-sm text-destructive">
          {saveError}
        </p>
      )}
      <ul aria-label={t("common.projects")} className="flex flex-col gap-2">
        {projects.map((project) => (
          <li key={project.id} className="flex flex-col gap-3 rounded-lg border p-3">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <span className="truncate">{project.name}</span>
                  {project.missing && (
                    <Badge variant="destructive">
                      {t("settings.projectsSection.folderMissing")}
                    </Badge>
                  )}
                </p>
                <p className="truncate text-xs text-muted-foreground">{project.path}</p>
                <p className="text-xs text-muted-foreground">
                  {t("settings.projectsSection.lastOpened", {
                    value: formatDistanceToNow(project.last_opened_at, { addSuffix: true }),
                  })}
                </p>
              </div>
              <div className="flex items-center gap-2 text-xs">
                <Label htmlFor={`network-${project.id}`}>
                  {t("settings.projectsSection.allowNetwork")}
                </Label>
                <Switch
                  id={`network-${project.id}`}
                  checked={project.allow_network}
                  onCheckedChange={(allow) => setNetwork(project.id, allow)}
                  aria-label={t("settings.projectsSection.allowNetworkAccessIn", {
                    name: project.name,
                  })}
                />
              </div>
              <Button
                variant="outline"
                size="sm"
                disabled={project.missing}
                onClick={() => navigate(`/projects/${project.id}`)}
              >
                {t("common.open")}
              </Button>
            </div>
            <Collapsible>
              <CollapsibleTrigger asChild>
                <Button variant="link" size="sm" className="h-auto px-0 text-xs">
                  {t("settings.projectsSection.runOnAnotherMachine")}
                </Button>
              </CollapsibleTrigger>
              <CollapsibleContent className="pt-2">
                <ProjectRemoteForm projectId={project.id} projectName={project.name} />
              </CollapsibleContent>
            </Collapsible>
          </li>
        ))}
      </ul>
    </>
  );
}
