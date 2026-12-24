import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type { ChatFolder, FileChange, Project, Session, SessionEnvelope } from "@/protocol";

const enc = encodeURIComponent;

/** Every chat, pinned ones first. */
export function useChats() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("sessions", { chats: true }),
    queryFn: () => host.get<Session[]>("/api/chats"),
  });
}

/** Every chat project (folder), by name. */
export function useChatFolders() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("chat-folders"),
    queryFn: () => host.get<ChatFolder[]>("/api/chat-folders"),
  });
}

/** A repository's sessions. */
export function useRepositorySessions(repositoryId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("sessions", { repository: repositoryId }),
    queryFn: () => host.get<Session[]>(`/api/repositories/${enc(repositoryId)}/sessions`),
  });
}

export function useRepository(repositoryId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("repositories", repositoryId),
    queryFn: () => host.get<Project>(`/api/repositories/${enc(repositoryId)}`),
  });
}

/** One session's details: its title, model and modes. */
export function useSession(sessionId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("sessions", sessionId),
    queryFn: () => host.get<Session>(`/api/sessions/${enc(sessionId)}`),
  });
}

/** Starts a chat, in a chat project when given. */
export function useCreateChat() {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (folderId?: string) =>
      host.post<Session>("/api/chats", folderId ? { folder_id: folderId } : {}),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.all("sessions") }),
  });
}

/** Starts a session in a repository with the host's default model. */
export function useCreateSession(repositoryId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.post<Session>(`/api/repositories/${enc(repositoryId)}/sessions`, {}),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.all("sessions") }),
  });
}

/** A shared session's events, read through its link's token. */
export const sharedPaths = {
  events: (token: string, query: string) => `/api/shared/${enc(token)}/events?${query}`,
  changes: (token: string) => `/api/shared/${enc(token)}/changes`,
};

export const sessionPaths = {
  events: (id: string, query: string) => `/api/sessions/${enc(id)}/events?${query}`,
  changes: (id: string) => `/api/sessions/${enc(id)}/changes`,
};

export type { FileChange, SessionEnvelope };
