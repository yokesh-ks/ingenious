import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type { GalleryPlaybook, PlaybookCheck, PlaybookRun, StartPlaybookRun } from "@/protocol";

/** How often runs are read again while one is running or waiting. */
export const RUNS_REFRESH_MS = 3000;

export const isLive = (run: PlaybookRun) => run.status === "running" || run.status === "waiting";

/** Which step a run is on, counted from one, and how many it has. */
export function progress(run: PlaybookRun): [number, number] {
  const total = run.steps.length;
  return [Math.min(Math.max(run.current_step, 0) + 1, total), total];
}

/** Every word of the query appears in the title, name, description, tags or package. */
export function matches(entry: GalleryPlaybook, query: string): boolean {
  const p = entry.playbook;
  const haystack = [p.title, p.name, p.description, ...p.tags, entry.package_name ?? ""]
    .join(" ")
    .toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.includes(word));
}

export const keyOf = (entry: GalleryPlaybook) => `${entry.package_id ?? ""}/${entry.playbook.name}`;

export function useGallery() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("playbooks"),
    queryFn: () => host.get<GalleryPlaybook[]>("/api/playbooks"),
  });
}

export function useRuns() {
  const host = useHost();
  const queries = useQueryClient();
  const refresh = () => void queries.invalidateQueries({ queryKey: hostKeys.all("playbook-runs") });
  const list = useQuery({
    queryKey: hostKeys.list("playbook-runs"),
    queryFn: () => host.get<PlaybookRun[]>("/api/playbooks/runs"),
    refetchInterval: (q) => ((q.state.data ?? []).some(isLive) ? RUNS_REFRESH_MS : false),
  });
  const start = useMutation({
    mutationFn: (body: StartPlaybookRun) => host.post<PlaybookRun>("/api/playbooks/runs", body),
    onSuccess: refresh,
  });
  const act = useMutation({
    mutationFn: ({ id, action }: { id: string; action: "approve" | "skip" | "stop" | "resume" }) =>
      host.post<PlaybookRun>(`/api/playbooks/runs/${encodeURIComponent(id)}/${action}`, {}),
    onSuccess: refresh,
  });
  return { list, start, act };
}

export function useValidate() {
  const host = useHost();
  return useMutation({
    mutationFn: (text: string) => host.post<PlaybookCheck>("/api/playbooks/validate", { text }),
  });
}
