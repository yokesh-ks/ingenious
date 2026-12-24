import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  Checkpoint,
  CheckpointChange,
  Session,
  SessionBranch,
  SessionShare,
  SessionStats,
} from "@/protocol";

const enc = encodeURIComponent;
const path = (id: string, rest: string) => `/api/sessions/${enc(id)}/${rest}`;

/** A session's checkpoints, to know which are kept. */
export function useCheckpoints(sessionId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("checkpoints", { sessionId }),
    queryFn: () => host.get<Checkpoint[]>(path(sessionId, "checkpoints")),
  });
}

/** What changed in the files since checkpoint `number`. */
export function useCheckpointChanges(sessionId: string, number: number, enabled: boolean) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("checkpoint-changes", `${sessionId}/${number}`),
    queryFn: () => host.get<CheckpointChange[]>(path(sessionId, `checkpoints/${number}/changes`)),
    enabled,
    staleTime: 0,
  });
}

/** Puts every file back as it was at checkpoint `number`; the host saves the files first. */
export function useRestoreCheckpoint(sessionId: string) {
  const host = useHost();
  return useMutation({
    mutationFn: (number: number) =>
      host.post<Checkpoint>(path(sessionId, `checkpoints/${number}/restore`), { confirm: true }),
  });
}

/** Keeps a checkpoint, so retention never removes it, or lets it go again. */
export function usePinCheckpoint(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: ({ number, pinned }: { number: number; pinned: boolean }) =>
      host.put<Checkpoint>(path(sessionId, `checkpoints/${number}/pin`), { pinned }),
    onSuccess: () =>
      queries.invalidateQueries({ queryKey: hostKeys.list("checkpoints", { sessionId }) }),
  });
}

/** The sessions that share this conversation, in order. */
export function useBranches(sessionId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("branches", { sessionId }),
    queryFn: () => host.get<SessionBranch[]>(path(sessionId, "branches")),
  });
}

/** Starts a branch before the user's message `seq`: with edited text, or for another reply when text is absent. */
export function useBranch(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (request: { seq: number; text?: string }) =>
      host.post<Session>(path(sessionId, "branch"), request),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.all("sessions") }),
  });
}

/** Starts a new project session from the conversation up to message `seq` and its reply. */
export function useFork(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (seq: number) => host.post<Session>(path(sessionId, `fork?through=${seq}`)),
    onSuccess: () => queries.invalidateQueries({ queryKey: hostKeys.all("sessions") }),
  });
}

/** Removes the last message the user typed and what followed. */
export function useUndo(sessionId: string) {
  const host = useHost();
  return useMutation({ mutationFn: () => host.post<unknown>(path(sessionId, "undo")) });
}

export function useSessionStats(sessionId: string, enabled: boolean) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("session-stats", sessionId),
    queryFn: () => host.get<SessionStats>(path(sessionId, "stats")),
    enabled,
    staleTime: 0,
  });
}

/** The session's read-only live link, if it has one. */
export function useShare(sessionId: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("session-share", sessionId),
    queryFn: () => host.get<SessionShare | null>(path(sessionId, "share")),
  });
}

export function useCreateShare(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.post<SessionShare>(path(sessionId, "share"), {}),
    onSuccess: (share) => queries.setQueryData(hostKeys.detail("session-share", sessionId), share),
  });
}

export function useRevokeShare(sessionId: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.delete(path(sessionId, "share")),
    onSuccess: () => queries.setQueryData(hostKeys.detail("session-share", sessionId), null),
  });
}
