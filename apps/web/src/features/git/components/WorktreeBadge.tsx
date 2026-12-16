import { FolderGit2Icon, FolderOpenIcon } from "lucide-react";
import { toast } from "sonner";
import { api } from "@/api/client";
import type { SessionWorktree } from "@/api/types";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { fileManagerName } from "@/lib/platform";

/**
 * The git worktree a session works in: its folder, and a button that shows
 * the folder in the system file manager. A removed worktree says so.
 */
export default function WorktreeBadge({
  sessionId,
  worktree,
}: {
  sessionId: string;
  worktree: SessionWorktree;
}) {
  function reveal() {
    api
      .openProjectIn({ session: sessionId }, "file_manager")
      .catch((err: Error) =>
        toast.error(t("git.worktreeBadge.couldNotOpen", { error: err.message })),
      );
  }
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label={t("git.worktreeBadge.worktree")}
      className="flex min-w-0 items-center gap-1 text-xs text-muted-foreground"
    >
      <FolderGit2Icon aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate" title={worktree.path}>
        {worktree.removed
          ? t("git.worktreeBadge.removed", { branch: worktree.branch })
          : worktree.path}
      </span>
      {!worktree.removed && (
        <Button
          type="button"
          size="icon"
          variant="ghost"
          className="size-6 shrink-0"
          title={t("git.worktreeBadge.showIn", { value: fileManagerName() })}
          aria-label={t("git.worktreeBadge.showTheWorktreeIn", { value: fileManagerName() })}
          onClick={reveal}
        >
          <FolderOpenIcon />
        </Button>
      )}
    </div>
  );
}
