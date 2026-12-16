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
  if (!projects) return <p className="text-sm text-muted-foreground">Loading projects…</p>;
  if (projects.length === 0) {
    return <p className="text-sm text-muted-foreground">No projects yet.</p>;
  }

  return (
    <>
      {saveError && (
        <p role="alert" className="text-sm text-destructive">
          {saveError}
        </p>
      )}
      <ul aria-label="Projects" className="flex flex-col gap-2">
        {projects.map((project) => (
          <li key={project.id} className="flex flex-col gap-3 rounded-lg border p-3">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <span className="truncate">{project.name}</span>
                  {project.missing && <Badge variant="destructive">Folder missing</Badge>}
                </p>
                <p className="truncate text-xs text-muted-foreground">{project.path}</p>
                <p className="text-xs text-muted-foreground">
                  Last opened {formatDistanceToNow(project.last_opened_at, { addSuffix: true })}
                </p>
              </div>
              <div className="flex items-center gap-2 text-xs">
                <Label htmlFor={`network-${project.id}`}>Allow network</Label>
                <Switch
                  id={`network-${project.id}`}
                  checked={project.allow_network}
                  onCheckedChange={(allow) => setNetwork(project.id, allow)}
                  aria-label={`Allow network access in ${project.name}`}
                />
              </div>
              <Button
                variant="outline"
                size="sm"
                disabled={project.missing}
                onClick={() => navigate(`/projects/${project.id}`)}
              >
                Open
              </Button>
            </div>
            <Collapsible>
              <CollapsibleTrigger asChild>
                <Button variant="link" size="sm" className="h-auto px-0 text-xs">
                  Run on another machine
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
