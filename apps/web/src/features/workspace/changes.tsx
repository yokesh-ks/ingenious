import { GitCommitHorizontal, Upload } from "lucide-react";
import { useState } from "react";
import { DiffView } from "@/components/markdown/diff-view";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { number, t } from "@/i18n";
import type { WorkingChange } from "@/protocol";
import {
  useChangeAction,
  useChanges,
  useCommit,
  useDraftMessage,
  useGitStatus,
  usePush,
} from "./api";

function changeLabel(change: WorkingChange): string {
  if (change.untracked) return t("workspace.changes.new");
  if (change.staged && change.unstaged) return t("workspace.changes.partlyStaged");
  if (change.staged) return t("workspace.changes.staged");
  return t("workspace.changes.modified");
}

/** The uncommitted changes: each file's diff, staged or not, with stage and discard, then commit and push. */
export function Changes({ base }: { base: string }) {
  const changes = useChanges(base);
  const status = useGitStatus(base);
  const act = useChangeAction(base);
  const [discarding, setDiscarding] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const list = changes.data ?? [];
  if (changes.isPending)
    return <p className="p-3 text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (changes.isError) {
    return (
      <p role="alert" className="p-3 text-sm text-fault">
        {t("workspacePanel.readFailed", { error: changes.error.message })}
      </p>
    );
  }
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-2 border-b border-line px-3 py-2 text-xs text-ink-muted">
        {status.data?.branch && (
          <Badge variant="outline">
            {status.data.detached
              ? t("git.gitBadge.detachedAt", { branch: status.data.branch })
              : status.data.branch}
          </Badge>
        )}
        <span>
          {list.length === 0
            ? t("workspace.changes.none")
            : t(
                list.length === 1 ? "workspace.changes.count.one" : "workspace.changes.count.other",
                { count: number(list.length) },
              )}
        </span>
      </div>
      <ul className="min-h-0 flex-1 overflow-y-auto" aria-label={t("workspace.tab.changes")}>
        {list.map((change) => (
          <li key={change.path} className="border-b border-line">
            <div className="flex items-center gap-2 px-3 py-1.5 text-sm">
              <button
                type="button"
                className="min-w-0 flex-1 truncate text-left font-mono text-xs hover:underline"
                aria-expanded={open === change.path}
                onClick={() => setOpen((o) => (o === change.path ? null : change.path))}
              >
                {change.path}
              </button>
              <Badge variant={change.untracked ? "done" : "outline"}>{changeLabel(change)}</Badge>
              <span className="text-xs text-added">+{number(change.additions)}</span>
              <span className="text-xs text-removed">-{number(change.deletions)}</span>
              <Button
                variant="ghost"
                size="sm"
                className="h-6 px-2 text-xs"
                disabled={act.isPending}
                onClick={() =>
                  act.mutate({
                    kind: "stage",
                    path: change.path,
                    staged: !change.staged || change.unstaged,
                  })
                }
              >
                {change.staged && !change.unstaged
                  ? t("workspace.changes.unstage")
                  : t("workspace.changes.stage")}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                className="h-6 px-2 text-xs text-fault"
                aria-label={t("workspace.changes.discardFile", { path: change.path })}
                onClick={() => setDiscarding(change.path)}
              >
                {t("workspace.changes.discard")}
              </Button>
            </div>
            {open === change.path && (
              <div className="px-3 pb-2">
                {change.diff ? (
                  <DiffView diff={change.diff} />
                ) : (
                  <p className="text-xs text-ink-muted">{t("workspace.changes.noDiff")}</p>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
      {act.error && (
        <p role="alert" className="px-3 py-1 text-xs text-fault">
          {act.error.message}
        </p>
      )}
      <CommitBox base={base} canCommit={list.some((c) => c.staged)} />
      <AlertDialog open={discarding !== null} onOpenChange={(o) => !o && setDiscarding(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("workspace.changes.discardTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("workspace.changes.discardBody", { path: discarding ?? "" })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("session.branches.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => discarding && act.mutate({ kind: "discard", path: discarding })}
            >
              {t("workspace.changes.discard")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function CommitBox({ base, canCommit }: { base: string; canCommit: boolean }) {
  const [message, setMessage] = useState("");
  const draft = useDraftMessage(base);
  const commit = useCommit(base);
  const push = usePush(base);
  const error = draft.error ?? commit.error ?? push.error;
  return (
    <div className="flex flex-col gap-2 border-t border-line p-3">
      <Textarea
        value={message}
        onChange={(e) => setMessage(e.target.value)}
        aria-label={t("workspace.git.message")}
        placeholder={t("workspace.git.message")}
        rows={2}
        className="text-sm"
      />
      <div className="flex flex-wrap gap-2">
        <Button
          variant="ghost"
          size="sm"
          disabled={draft.isPending}
          onClick={() => draft.mutate(undefined, { onSuccess: (d) => setMessage(d.message) })}
        >
          {draft.isPending ? t("workspace.git.drafting") : t("workspace.git.draft")}
        </Button>
        <Button
          size="sm"
          className="gap-1.5"
          disabled={!canCommit || !message.trim() || commit.isPending}
          onClick={() => commit.mutate(message.trim(), { onSuccess: () => setMessage("") })}
        >
          <GitCommitHorizontal aria-hidden className="size-3.5" />
          {commit.isPending ? t("workspace.git.committing") : t("workspace.git.commit")}
        </Button>
        <Button
          variant="outline"
          size="sm"
          className="gap-1.5"
          disabled={push.isPending}
          onClick={() => push.mutate()}
        >
          <Upload aria-hidden className="size-3.5" />
          {push.isPending ? t("workspace.git.pushing") : t("workspace.git.push")}
        </Button>
      </div>
      {commit.data && (
        <p role="status" className="text-xs text-done">
          {t("workspace.git.committed", {
            sha: commit.data.sha.slice(0, 7),
            summary: commit.data.summary,
          })}
        </p>
      )}
      {push.data && (
        <p role="status" className="text-xs text-done">
          {t("workspace.git.pushed", { branch: push.data.branch, remote: push.data.remote })}
        </p>
      )}
      {error && (
        <p role="alert" className="text-xs text-fault">
          {error.message}
        </p>
      )}
    </div>
  );
}
