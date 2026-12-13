import { formatDistanceToNow } from "date-fns";
import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Project } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { navigate } from "@/lib/router";

/** Every project the user has opened, with its path and when it was last
 * opened (PRD §6.2 Settings). A project whose folder was deleted from disk is
 * marked, not hidden. */
export default function ProjectsSection() {
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [error, setError] = useState<string | null>(null);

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

  if (error) return <p className="text-sm text-destructive">{error}</p>;
  if (!projects) return <p className="text-sm text-muted-foreground">Loading projects…</p>;
  if (projects.length === 0) {
    return <p className="text-sm text-muted-foreground">No projects yet.</p>;
  }

  return (
    <ul aria-label="Projects" className="flex flex-col gap-2">
      {projects.map((project) => (
        <li
          key={project.id}
          className="flex items-center justify-between gap-3 rounded-lg border p-3"
        >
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
          <Button
            variant="outline"
            size="sm"
            disabled={project.missing}
            onClick={() => navigate(`/projects/${project.id}`)}
          >
            Open
          </Button>
        </li>
      ))}
    </ul>
  );
}
