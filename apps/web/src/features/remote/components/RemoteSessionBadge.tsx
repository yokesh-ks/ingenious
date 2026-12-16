import { ServerIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import type { RemoteSession } from "@/api/types";
import { Button } from "@/components/ui/button";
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
        toast.success("The session now runs on this machine");
        onResumed?.();
      },
      (err: Error) => {
        setResuming(false);
        toast.error(`Could not resume the session here: ${err.message}`);
      },
    );
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label="Remote machine"
      className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground"
    >
      <ServerIcon aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate" title={remote.target}>
        Runs on {remote.target}
      </span>
      <Button
        type="button"
        variant="link"
        size="sm"
        className="h-auto px-1 text-xs"
        disabled={resuming || running}
        title={running ? "The session can move once this turn has finished." : undefined}
        onClick={resume}
      >
        Resume here
      </Button>
    </div>
  );
}
