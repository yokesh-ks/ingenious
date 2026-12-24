import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { useHost } from "@/host";
import { relative, t } from "@/i18n";
import type { ArtifactComment, SharedArtifact } from "@/protocol";

const enc = encodeURIComponent;

/**
 * /shared/a/:token: an artifact opened through its link, with no pairing. The
 * page runs sandboxed in its own origin; a commenter can leave comments beside it.
 */
export function SharedArtifactPage({ token }: { token: string }) {
  const host = useHost();
  const base = `/api/shared/artifacts/${enc(token)}`;
  const about = useQuery({
    queryKey: ["shared-artifact", token],
    queryFn: () => host.get<SharedArtifact>(base),
    retry: false,
  });
  if (about.isError) {
    return (
      <main className="grid min-h-dvh place-items-center p-8">
        <p role="alert" className="text-ink-muted">
          {t("share.sharedSessionPage.thisLinkDoesNotExist")}
        </p>
      </main>
    );
  }
  const canComment = about.data?.role === "commenter" || about.data?.role === "editor";
  return (
    <main className="flex h-dvh flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <h1 className="min-w-0 flex-1 truncate font-medium">{about.data?.title ?? ""}</h1>
        {about.data && <Badge variant="outline">{t("artifacts.share.shared")}</Badge>}
      </header>
      <div className="flex min-h-0 flex-1">
        {about.data && (
          <iframe
            title={about.data.title}
            src={`${host.base}${base}/page`}
            sandbox="allow-scripts"
            className="min-w-0 flex-1 border-0 bg-white"
          />
        )}
        {about.data && canComment && <Comments path={`${base}/comments`} />}
      </div>
    </main>
  );
}

function Comments({ path }: { path: string }) {
  const host = useHost();
  const queries = useQueryClient();
  const [author, setAuthor] = useState("");
  const [body, setBody] = useState("");
  const comments = useQuery({
    queryKey: ["shared-comments", path],
    queryFn: () => host.get<ArtifactComment[]>(path),
  });
  const add = useMutation({
    mutationFn: () =>
      host.post<ArtifactComment>(path, { author: author.trim(), body: body.trim() }),
    onSuccess: (left) => {
      queries.setQueryData<ArtifactComment[]>(["shared-comments", path], (old) => [
        ...(old ?? []),
        left,
      ]);
      setBody("");
    },
  });
  const ready = author.trim() && body.trim();
  return (
    <aside
      aria-labelledby="comments-heading"
      className="flex w-80 shrink-0 flex-col border-l border-line bg-surface"
    >
      <h2 id="comments-heading" className="border-b border-line px-4 py-3 font-medium">
        {t("artifacts.share.comments.heading")}
      </h2>
      <ul className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
        {(comments.data ?? []).length === 0 && (
          <li className="text-sm text-ink-muted">{t("artifacts.share.comments.none")}</li>
        )}
        {comments.data?.map((comment) => (
          <li key={comment.id} className="flex flex-col gap-0.5 text-sm">
            <span className="text-xs text-ink-muted">
              {t("artifacts.share.comments.by", {
                author: comment.author,
                when: relative(comment.created_at),
              })}
            </span>
            <p className="whitespace-pre-wrap">{comment.body}</p>
          </li>
        ))}
      </ul>
      <form
        className="flex flex-col gap-2 border-t border-line p-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) add.mutate();
        }}
      >
        <Input
          value={author}
          onChange={(e) => setAuthor(e.target.value)}
          aria-label={t("artifacts.share.comments.name")}
          placeholder={t("artifacts.share.comments.name")}
        />
        <Textarea
          value={body}
          onChange={(e) => setBody(e.target.value)}
          aria-label={t("artifacts.share.comments.comment")}
          placeholder={t("artifacts.share.comments.comment")}
          rows={3}
        />
        {add.error && (
          <p role="alert" className="text-xs text-fault">
            {add.error.message}
          </p>
        )}
        <Button type="submit" size="sm" disabled={!ready || add.isPending}>
          {t("artifacts.share.comments.send")}
        </Button>
      </form>
    </aside>
  );
}
