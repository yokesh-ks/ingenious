import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  ChatDocument,
  ModelCatalog,
  SearchSettings,
  Session,
  SessionModel,
  Skill,
  Toolset,
  ToolsetChoice,
} from "@/protocol";

const enc = encodeURIComponent;
const sessionPath = (id: string, rest: string) => `/api/sessions/${enc(id)}/${rest}`;

/** The models every provider offers, and the host's default. */
export function useModelCatalog() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("models"),
    queryFn: () => host.get<ModelCatalog>("/api/models"),
  });
}

/** Switches a session's model or effort; the session's details update from the answer. */
export function useSetModel(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (model: SessionModel) =>
      host.put<Session>(sessionPath(sessionId, "model"), { model }),
    onSuccess: (session) => queries.setQueryData(hostKeys.detail("sessions", sessionId), session),
  });
}

/** A chat's search mode, sources and sites. */
export function useSearchSettings(sessionId: string, enabled: boolean) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("search-mode", sessionId),
    queryFn: () => host.get<SearchSettings>(sessionPath(sessionId, "search-mode")),
    enabled,
  });
}

export function useSetSearchSettings(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (settings: SearchSettings) =>
      host.put<SearchSettings>(sessionPath(sessionId, "search-mode"), settings),
    onSuccess: (saved) => queries.setQueryData(hostKeys.detail("search-mode", sessionId), saved),
  });
}

/** Every toolset the host offers. */
export function useToolsets() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("toolsets"),
    queryFn: () => host.get<Toolset[]>("/api/toolsets"),
  });
}

/** Which optional toolsets a session has on; null toolsets means all of them. */
export function useToolsetChoice(sessionId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("toolsets", sessionId),
    queryFn: () => host.get<ToolsetChoice>(sessionPath(sessionId, "toolsets")),
  });
}

export function useSetToolsets(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (toolsets: string[] | null) =>
      host.put<ToolsetChoice>(sessionPath(sessionId, "toolsets"), { toolsets }),
    onSuccess: (saved) => queries.setQueryData(hostKeys.detail("toolsets", sessionId), saved),
  });
}

/** The toolsets on after turning `id` on or off; turning one off while all are on keeps the others on. */
export function toggledToolsets(all: Toolset[], on: string[] | null, id: string): string[] {
  const chosen = on ?? all.filter((set) => set.optional).map((set) => set.id);
  return chosen.includes(id) ? chosen.filter((kept) => kept !== id) : [...chosen, id];
}

export function toolsetOn(set: Toolset, on: string[] | null): boolean {
  return !set.optional || on === null || on.includes(set.id);
}

/** Installed skills; the enabled ones are offered as slash commands. */
export function useSkills() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("skills"),
    queryFn: () => host.get<Skill[]>("/api/skills"),
  });
}

/** Summarises the earlier conversation to free the model's context. */
export function useCompact(sessionId: string) {
  const host = useHost();
  return useMutation({
    mutationFn: () => host.post<unknown>(sessionPath(sessionId, "compact"), {}),
  });
}

/** A chat's documents, which the agent searches to answer. */
export function useDocuments(sessionId: string, enabled: boolean) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("documents", { sessionId }),
    queryFn: () => host.get<ChatDocument[]>(sessionPath(sessionId, "documents")),
    enabled,
  });
}

export function useAddDocument(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (file: File) =>
      host.put<ChatDocument>(sessionPath(sessionId, `documents/${enc(file.name)}`), file),
    onSettled: () =>
      queries.invalidateQueries({ queryKey: hostKeys.list("documents", { sessionId }) }),
  });
}

export function useRemoveDocument(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => host.delete(sessionPath(sessionId, `documents/${enc(name)}`)),
    onSettled: () =>
      queries.invalidateQueries({ queryKey: hostKeys.list("documents", { sessionId }) }),
  });
}
