import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useHost } from "@/host";
import type {
  CommitMessageDraft,
  CommitResult,
  DirectoryListing,
  FileContent,
  GitStatus,
  PushResult,
  SearchResults,
  WorkingChange,
} from "@/protocol";

/** `route?name=value`, with the value encoded. */
export function withQuery(route: string, name: string, value: string): string {
  return `${route}?${name}=${encodeURIComponent(value)}`;
}

/** A child's path inside a folder; the root folder is "". */
export function childPath(folder: string, name: string): string {
  return folder ? `${folder}/${name}` : name;
}

/** Every workspace read is keyed by its base (a session's or a repository's), so two panels never mix. */
const key = (base: string, ...rest: unknown[]) => ["workspace", base, ...rest];

export function useDirectory(base: string, path: string, enabled = true) {
  const host = useHost();
  return useQuery({
    queryKey: key(base, "directory", path),
    queryFn: () => host.get<DirectoryListing>(withQuery(`${base}/directory`, "path", path)),
    enabled,
  });
}

export function useFileSearch(base: string, query: string) {
  const host = useHost();
  return useQuery({
    queryKey: key(base, "search", query),
    queryFn: () => host.get<SearchResults>(withQuery(`${base}/search`, "q", query)),
    enabled: query.length > 0,
  });
}

export function useFile(base: string, path: string, enabled = true) {
  const host = useHost();
  return useQuery({
    queryKey: key(base, "file", path),
    queryFn: () => host.get<FileContent>(withQuery(`${base}/file`, "path", path)),
    enabled,
    staleTime: 0,
  });
}

export function useSaveFile(base: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (file: { path: string; content: string }) =>
      host.put<FileContent>(`${base}/file`, file),
    onSuccess: (saved) => {
      queries.setQueryData(key(base, "file", saved.path), saved);
      void queries.invalidateQueries({ queryKey: key(base, "git") });
    },
  });
}

export function useChanges(base: string) {
  const host = useHost();
  return useQuery({
    queryKey: key(base, "git", "changes"),
    queryFn: () => host.get<WorkingChange[]>(`${base}/git/changes`),
    staleTime: 0,
  });
}

export function useGitStatus(base: string) {
  const host = useHost();
  return useQuery({
    queryKey: key(base, "git", "status"),
    queryFn: () => host.get<GitStatus>(`${base}/git/status`),
  });
}

/** Stages or unstages a file, or discards its changes; the host answers with the new list. */
export function useChangeAction(base: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (
      action: { kind: "stage"; path: string; staged: boolean } | { kind: "discard"; path: string },
    ) =>
      action.kind === "stage"
        ? host.post<WorkingChange[]>(`${base}/git/stage`, {
            path: action.path,
            staged: action.staged,
          })
        : host.post<WorkingChange[]>(`${base}/git/discard`, { path: action.path }),
    onSuccess: (list) => {
      queries.setQueryData(key(base, "git", "changes"), list);
      void queries.invalidateQueries({ queryKey: key(base, "git", "status") });
      void queries.invalidateQueries({ queryKey: key(base, "file") });
    },
  });
}

export function useDraftMessage(base: string) {
  const host = useHost();
  return useMutation({
    mutationFn: () => host.post<CommitMessageDraft>(`${base}/commit-message`, {}),
  });
}

export function useCommit(base: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (message: string) => host.post<CommitResult>(`${base}/git/commit`, { message }),
    onSuccess: () => queries.invalidateQueries({ queryKey: key(base, "git") }),
  });
}

export function usePush(base: string) {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: () => host.post<PushResult>(`${base}/git/push`, {}),
    onSuccess: () => queries.invalidateQueries({ queryKey: key(base, "git") }),
  });
}

export const workspaceKey = key;
