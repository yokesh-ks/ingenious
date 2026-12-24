import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  Artifact,
  ArtifactComment,
  ArtifactFolder,
  ArtifactFromTemplate,
  ArtifactKind,
  ArtifactShare,
  ShareRole,
} from "@/protocol";

const enc = encodeURIComponent;
const artifactsKey = hostKeys.list("artifacts");
const foldersKey = hostKeys.list("artifact-folders");

export function useArtifacts() {
  const host = useHost();
  const client = useQueryClient();
  const list = useQuery({
    queryKey: artifactsKey,
    queryFn: () => host.get<Artifact[]>("/api/artifacts"),
  });
  const replace = (saved: Artifact) =>
    client.setQueryData<Artifact[]>(artifactsKey, (now) =>
      (now ?? []).map((a) => (a.id === saved.id ? saved : a)),
    );
  return {
    list,
    move: useMutation({
      mutationFn: ({ id, folder }: { id: string; folder: string | null }) =>
        host.put<Artifact>(`/api/artifacts/${enc(id)}/folder`, { folder_id: folder }),
      onSuccess: replace,
    }),
    create: useMutation({
      mutationFn: (body: {
        kind: ArtifactKind;
        title: string;
        folder_id: string | null;
        brief: string | null;
      }) => host.post<ArtifactFromTemplate>("/api/artifacts/from-template", body),
      onSuccess: () => client.invalidateQueries({ queryKey: artifactsKey }),
    }),
  };
}

export function useFolders() {
  const host = useHost();
  const client = useQueryClient();
  const list = useQuery({
    queryKey: foldersKey,
    queryFn: () => host.get<ArtifactFolder[]>("/api/artifact-folders"),
  });
  const refresh = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: foldersKey }),
      client.invalidateQueries({ queryKey: artifactsKey }),
    ]);
  return {
    list,
    create: useMutation({
      mutationFn: (name: string) => host.post<ArtifactFolder>("/api/artifact-folders", { name }),
      onSuccess: refresh,
    }),
    rename: useMutation({
      mutationFn: ({ id, name }: { id: string; name: string }) =>
        host.patch<ArtifactFolder>(`/api/artifact-folders/${enc(id)}`, { name }),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`/api/artifact-folders/${enc(id)}`),
      onSuccess: refresh,
    }),
  };
}

export function useShare(id: string, enabled: boolean) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("artifact-share", id);
  const path = `/api/artifacts/${enc(id)}/share`;
  const share = useQuery({
    queryKey: key,
    queryFn: () => host.get<ArtifactShare | null>(path),
    enabled,
  });
  const refresh = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: key }),
      client.invalidateQueries({ queryKey: artifactsKey }),
    ]);
  return {
    share,
    save: useMutation({
      mutationFn: (role: ShareRole) => host.post<ArtifactShare>(path, { role }),
      onSuccess: refresh,
    }),
    revoke: useMutation({ mutationFn: () => host.delete(path), onSuccess: refresh }),
  };
}

export function useComments(id: string, enabled: boolean) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("artifact-comments", id);
  const path = `/api/artifacts/${enc(id)}/comments`;
  const comments = useQuery({
    queryKey: key,
    queryFn: () => host.get<ArtifactComment[]>(path),
    enabled,
  });
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    comments,
    add: useMutation({
      mutationFn: (body: { body: string; parent_id: number | null }) =>
        host.post<ArtifactComment>(path, body),
      onSuccess: refresh,
    }),
    resolve: useMutation({
      mutationFn: ({ comment, resolved }: { comment: number; resolved: boolean }) =>
        host.post<ArtifactComment>(`${path}/${comment}/resolve`, { resolved }),
      onSuccess: refresh,
    }),
    send: useMutation({
      mutationFn: (comment: number) => host.post<ArtifactComment>(`${path}/${comment}/send`),
      onSuccess: refresh,
    }),
  };
}

/** Comments grouped into threads: each first comment with its replies, oldest first. */
export function threadsOf(
  comments: readonly ArtifactComment[],
): Array<{ first: ArtifactComment; replies: ArtifactComment[] }> {
  const firsts = comments.filter((c) => c.parent_id === undefined || c.parent_id === null);
  return firsts
    .toSorted((a, b) => a.created_at - b.created_at)
    .map((first) => ({
      first,
      replies: comments
        .filter((c) => c.parent_id === first.id)
        .toSorted((a, b) => a.created_at - b.created_at),
    }));
}
