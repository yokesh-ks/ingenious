import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { HostError, hostKeys, useHost } from "@/host";
import type {
  CreateScratchpadRequest,
  Scratchpad,
  ScratchpadVersion,
  Session,
  UpdateScratchpadRequest,
} from "@/protocol";

const enc = encodeURIComponent;
const one = (id: string) => `/api/scratchpads/${enc(id)}`;

export function useScratchpads() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("scratchpads"),
    queryFn: () => host.get<Scratchpad[]>("/api/scratchpads"),
  });
}

export function useScratchpad(id: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("scratchpads", id),
    queryFn: () => host.get<Scratchpad>(one(id)),
  });
}

export function useCreateScratchpad() {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (request: CreateScratchpadRequest) =>
      host.post<Scratchpad>("/api/scratchpads", request),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.list("scratchpads") }),
  });
}

export function useDeleteScratchpad(id: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.delete(one(id)),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.all("scratchpads") }),
  });
}

/**
 * Text kept when the chat changed the scratchpad while the user typed: the
 * user's text, plus what the chat added after the text both started from.
 */
export function merge(shown: string, latest: string, mine: string): string {
  if (latest === shown) return mine;
  if (mine === shown) return latest;
  if (latest.startsWith(shown)) return mine + latest.slice(shown.length);
  return `${mine}\n\n${latest}`;
}

/**
 * Saves the title and text. When the host refuses because the chat changed
 * the scratchpad since it was shown, both texts are merged and saved again.
 */
export async function saveScratchpad(
  host: ReturnType<typeof useHost>,
  id: string,
  shown: Scratchpad,
  edit: { title: string; body: string },
): Promise<{ saved: Scratchpad; merged: boolean }> {
  const request: UpdateScratchpadRequest = { ...edit, base: shown.updated_at };
  try {
    return { saved: await host.put<Scratchpad>(one(id), request), merged: false };
  } catch (error) {
    if (!(error instanceof HostError && error.status === 409)) throw error;
    const latest = await host.get<Scratchpad>(one(id));
    const body = merge(shown.body, latest.body, edit.body);
    const saved = await host.put<Scratchpad>(one(id), {
      title: edit.title,
      body,
      base: latest.updated_at,
    });
    return { saved, merged: true };
  }
}

export function useVersions(id: string, enabled: boolean) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("scratchpad-versions", { id }),
    queryFn: () => host.get<ScratchpadVersion[]>(`${one(id)}/versions`),
    enabled,
    staleTime: 0,
  });
}

export function useRestoreVersion(id: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (seq: number) => host.post<Scratchpad>(`${one(id)}/versions/${seq}/restore`, {}),
    onSuccess: (saved) => {
      queries.setQueryData(hostKeys.detail("scratchpads", id), saved);
      void queries.invalidateQueries({ queryKey: hostKeys.list("scratchpad-versions", { id }) });
    },
  });
}

/** The chat beside a scratchpad; the host starts it on first open. */
export function useScratchpadChat(id: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.post<Session>(`${one(id)}/chat`, {}),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.detail("scratchpads", id) }),
  });
}

/** Saves a scratchpad to the Work Wiki or publishes it as an artifact. */
export function usePromote(id: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (target: "wiki" | "artifact") =>
      host.post<Scratchpad>(`${one(id)}/promote/${target}`, {}),
    onSuccess: (saved) => queries.setQueryData(hostKeys.detail("scratchpads", id), saved),
  });
}
