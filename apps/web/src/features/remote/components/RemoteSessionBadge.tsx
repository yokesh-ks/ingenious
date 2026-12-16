import { ServerIcon } from "lucide-react";
import type { RemoteSession } from "@/api/types";

/** Says which machine a session runs on, when it runs on another one
 * (PRD §6.2 Remote execution); nothing for a session that runs here. */
export default function RemoteSessionBadge({ remote }: { remote: RemoteSession | null }) {
  if (!remote) return null;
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
    </div>
  );
}
