import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  ReviewerConfig,
  ReviewJob,
  ReviewJobDetail,
  ReviewMemory,
  ReviewMemoryCleared,
  ReviewMemoryKind,
  ReviewMemorySettings,
  ReviewMemorySource,
  ReviewMemorySync,
  ReviewMetrics,
  ReviewRepos,
} from "@/protocol";

const enc = encodeURIComponent;
const jobsKey = hostKeys.list("reviewer-jobs");

/** How often the jobs list is read while a job is queued or running. */
export const BUSY_REFRESH_MS = 4000;

export function useJobs() {
  const host = useHost();
  return useQuery({
    queryKey: jobsKey,
    queryFn: () => host.get<ReviewJob[]>("/api/reviewer/jobs?limit=200"),
    refetchInterval: (query) =>
      (query.state.data ?? []).some((j) => j.state === "queued" || j.state === "running")
        ? BUSY_REFRESH_MS
        : false,
  });
}

export function useJob(id: string | null) {
  const host = useHost();
  const client = useQueryClient();
  const detail = useQuery({
    queryKey: hostKeys.detail("reviewer-jobs", id ?? ""),
    queryFn: () => host.get<ReviewJobDetail>(`/api/reviewer/jobs/${enc(id ?? "")}`),
    enabled: id !== null,
  });
  const retry = useMutation({
    mutationFn: () => host.post<ReviewJob>(`/api/reviewer/jobs/${enc(id ?? "")}/retry`),
    onSuccess: () => client.invalidateQueries({ queryKey: jobsKey }),
  });
  return { detail, retry };
}

export function useConfig() {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("reviewer", "config");
  const config = useQuery({
    queryKey: key,
    queryFn: () => host.get<ReviewerConfig>("/api/reviewer/config"),
  });
  const save = useMutation({
    mutationFn: (next: ReviewerConfig) => host.put<ReviewerConfig>("/api/reviewer/config", next),
    onSuccess: (saved) => client.setQueryData(key, saved),
  });
  return { config, save };
}

export function useRepos() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("reviewer-repos"),
    queryFn: () => host.get<ReviewRepos>("/api/reviewer/repos"),
  });
}

export type MemoryFilters = {
  scope: string | null;
  kind: ReviewMemoryKind | null;
  source: ReviewMemorySource | null;
  query: string;
};

/** The memory list's address for the filters. */
export function memoryPath(filters: MemoryFilters): string {
  const params = new URLSearchParams();
  if (filters.scope) params.set("scope", filters.scope);
  if (filters.kind) params.set("kind", filters.kind);
  if (filters.source) params.set("source", filters.source);
  if (filters.query.trim()) params.set("q", filters.query.trim());
  const text = params.toString().replaceAll("+", "%20");
  return text ? `/api/reviewer/memory?${text}` : "/api/reviewer/memory";
}

export function useMemory(filters: MemoryFilters) {
  const host = useHost();
  const client = useQueryClient();
  const all = hostKeys.all("reviewer-memory");
  const list = useQuery({
    queryKey: [...all, "list", filters],
    queryFn: () => host.get<ReviewMemory[]>(memoryPath(filters)),
  });
  const refresh = () => client.invalidateQueries({ queryKey: all });
  return {
    list,
    add: useMutation({
      mutationFn: (body: { repo: string | null; kind: ReviewMemoryKind; content: string }) =>
        host.post<ReviewMemory>("/api/reviewer/memory", body),
      onSuccess: refresh,
    }),
    save: useMutation({
      mutationFn: ({
        id,
        ...body
      }: {
        id: string;
        repo: string | null;
        kind: ReviewMemoryKind;
        content: string;
      }) => host.put<ReviewMemory>(`/api/reviewer/memory/${enc(id)}`, body),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`/api/reviewer/memory/${enc(id)}`),
      onSuccess: refresh,
    }),
    clear: useMutation({
      mutationFn: () =>
        host.post<ReviewMemoryCleared>("/api/reviewer/memory/clear", {
          scope: filters.scope,
          kind: filters.kind,
          source: filters.source,
          query: filters.query.trim() || null,
        }),
      onSuccess: refresh,
    }),
  };
}

export function useMemorySettings() {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("reviewer", "memory-settings");
  const settings = useQuery({
    queryKey: key,
    queryFn: () => host.get<ReviewMemorySettings>("/api/reviewer/memory/settings"),
  });
  return {
    settings,
    save: useMutation({
      mutationFn: (next: ReviewMemorySettings) =>
        host.put<ReviewMemorySettings>("/api/reviewer/memory/settings", next),
      onSuccess: (saved) => client.setQueryData(key, saved),
    }),
    sync: useMutation({
      mutationFn: () => host.post<ReviewMemorySync>("/api/reviewer/memory/sync", {}),
      onSuccess: () => client.invalidateQueries({ queryKey: hostKeys.all("reviewer-memory") }),
    }),
  };
}

export function useMetrics(weeks: number) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("reviewer-metrics", { weeks }),
    queryFn: () => host.get<ReviewMetrics>(`/api/reviewer/metrics?weeks=${weeks}`),
  });
}
