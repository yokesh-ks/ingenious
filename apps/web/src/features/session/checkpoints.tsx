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
import { number, t } from "@/i18n";
import {
  useCheckpointChanges,
  useCheckpoints,
  usePinCheckpoint,
  useRestoreCheckpoint,
} from "./actions-api";

/** Compare, Restore and Keep for a checkpoint's line in the transcript. */
export function CheckpointActions({
  sessionId,
  checkpoint,
}: {
  sessionId: string;
  checkpoint: number;
}) {
  const [comparing, setComparing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const list = useCheckpoints(sessionId);
  const changes = useCheckpointChanges(sessionId, checkpoint, comparing);
  const restore = useRestoreCheckpoint(sessionId);
  const pin = usePinCheckpoint(sessionId);
  const kept = list.data?.find((c) => c.number === checkpoint)?.pinned;
  const error = restore.error ?? pin.error ?? changes.error;
  return (
    <div className="flex flex-col items-center gap-1.5">
      <div className="flex items-center gap-1">
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-xs"
          aria-expanded={comparing}
          onClick={() => setComparing((c) => !c)}
        >
          {t("session.checkpoint.compare")}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-xs"
          disabled={restore.isPending}
          onClick={() => setConfirming(true)}
        >
          {restore.isPending ? t("session.checkpoint.restoring") : t("session.checkpoint.restore")}
        </Button>
        {kept !== undefined && (
          <Button
            variant="ghost"
            size="sm"
            className="h-6 px-2 text-xs aria-pressed:text-ink"
            aria-pressed={kept}
            title={t("session.checkpoint.keepHint")}
            disabled={pin.isPending}
            onClick={() => pin.mutate({ number: checkpoint, pinned: !kept })}
          >
            {kept ? t("session.checkpoint.kept") : t("session.checkpoint.keep")}
          </Button>
        )}
      </div>
      {error && (
        <p role="alert" className="text-xs text-fault">
          {error.message}
        </p>
      )}
      {comparing && (
        <section
          aria-label={t("session.checkpoint.changes")}
          className="flex w-full flex-col gap-2 text-left"
        >
          {changes.isPending ? (
            <p className="text-center text-xs text-ink-muted">{t("session.checkpoint.loading")}</p>
          ) : changes.data?.length === 0 ? (
            <p className="text-center text-xs text-ink-muted">
              {t("session.checkpoint.noChanges")}
            </p>
          ) : (
            changes.data?.map((change) => (
              <div key={change.path} className="flex flex-col gap-1">
                <p className="flex items-center gap-2 font-mono text-xs">
                  <Badge variant="outline">
                    {change.change === "added"
                      ? t("session.checkpoint.added")
                      : change.change === "deleted"
                        ? t("session.checkpoint.deleted")
                        : t("session.checkpoint.modified")}
                  </Badge>
                  <span className="min-w-0 truncate">{change.path}</span>
                  <span className="text-added">+{number(change.additions)}</span>
                  <span className="text-removed">-{number(change.deletions)}</span>
                </p>
                {change.diff && <DiffView diff={change.diff} />}
              </div>
            ))
          )}
        </section>
      )}
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("session.checkpoint.restoreFiles")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("session.checkpoint.confirm", { number: number(checkpoint) })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("session.checkpoint.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => restore.mutate(checkpoint, { onSuccess: () => setComparing(false) })}
            >
              {t("session.checkpoint.restoreFiles")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
