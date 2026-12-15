import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Project } from "@/api/types";

/** Tells every mounted `useProject` of this project to show its new details. */
const PROJECT_CHANGED = "ingenious:project-changed";

export function notifyProjectChanged(project: Project) {
  window.dispatchEvent(new CustomEvent(PROJECT_CHANGED, { detail: project }));
}

/** Tells every list of recent projects (the sidebar's) that a folder was opened elsewhere. */
const PROJECT_OPENED = "ingenious:project-opened";

export function notifyProjectOpened(project: Project) {
  window.dispatchEvent(new CustomEvent(PROJECT_OPENED, { detail: project }));
}

/** Calls `onOpened` with each project that `notifyProjectOpened` reports. */
export function useProjectOpened(onOpened: (project: Project) => void) {
  useEffect(() => {
    const listener = (event: Event) => onOpened((event as CustomEvent<Project>).detail);
    window.addEventListener(PROJECT_OPENED, listener);
    return () => window.removeEventListener(PROJECT_OPENED, listener);
  }, [onOpened]);
}

/** The project a route refers to, by id. */
export function useProject(projectId: string | null) {
  const [project, setProject] = useState<Project | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (projectId === null) {
      setProject(null);
      return;
    }
    let cancelled = false;
    api.getProject(projectId).then(
      (found) => !cancelled && setProject(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    const onChanged = (event: Event) => {
      const changed = (event as CustomEvent<Project>).detail;
      if (changed.id === projectId) setProject(changed);
    };
    window.addEventListener(PROJECT_CHANGED, onChanged);
    return () => {
      cancelled = true;
      window.removeEventListener(PROJECT_CHANGED, onChanged);
    };
  }, [projectId]);

  return { project, error };
}
