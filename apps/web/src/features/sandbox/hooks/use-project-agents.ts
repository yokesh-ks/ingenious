import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ProjectAgents } from "@/api/types";

/** The agents a project defines, read when the project opens; `null` for a
 * chat, while they load, or when they could not be read. */
export function useProjectAgents(projectId: string | null) {
  const [agents, setAgents] = useState<ProjectAgents | null>(null);

  useEffect(() => {
    setAgents(null);
    if (projectId === null) return;
    let cancelled = false;
    api.projectAgents(projectId).then(
      (found) => !cancelled && setAgents(found),
      () => !cancelled && setAgents(null),
    );
    return () => {
      cancelled = true;
    };
  }, [projectId]);

  return agents;
}
