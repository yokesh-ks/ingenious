import { ServerIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import type { RemoteSession } from "@/api/types";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { remoteApi } from "../api/remote-api";

/**
 * Says which machine a session runs on, when it runs on another one, and
 * offers to resume it on this machine with the same history (PRD §6.2
 * Remote execution); nothing for a session that runs here.
 */
export default function RemoteSessionBadge({
  sessionId,
  remote,
  running = false,
  onResumed,
}: {
  sessionId: string;
  remote: RemoteSession | null;
  /** True while a turn runs, when it cannot move. */
  running?: boolean;
  /** Called once the session runs here. */
  onResumed?: () => void;
}) {
  const [resuming, setResuming] = useState(false);
  if (!remote) return null;

  function resume() {
    setResuming(true);
    remoteApi.resumeHere(sessionId).then(
      () => {
        setResuming(false);
        toast.success(t("remote.remoteSessionBadge.nowRunsHere"));
        onResumed?.();
      },
      (err: Error) => {
        setResuming(false);
        toast.error(t("remote.remoteSessionBadge.couldNotResume", { error: err.message }));
      },
    );
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label={t("remote.remoteSessionBadge.remoteMachine")}
      className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground"
    >
      <ServerIcon aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate" title={remote.target}>
        {t("remote.remoteSessionBadge.runsOn", { target: remote.target })}
      </span>
      <Button
        type="button"
        variant="link"
        size="sm"
        className="h-auto px-1 text-xs"
        disabled={resuming || running}
        title={running ? t("remote.remoteSessionBadge.theSessionCanMoveOnce") : undefined}
        onClick={resume}
      >
        {t("remote.remoteSessionBadge.resumeHere")}
      </Button>
    </div>
  );
}
