import { useNavigate } from "@tanstack/react-router";
import { useCallback } from "react";
import { t } from "@/i18n";
import { useSession } from "./api";
import { BranchSwitcher } from "./branches";
import { Composer } from "./composer/composer";
import { MediaButton } from "./media";
import { RunPanel } from "./run-panel";
import { ShareButton } from "./share";
import { Transcript } from "./transcript/transcript";
import { useLiveSession } from "./use-live-session";

/** One session: its title and controls, the live transcript and the composer. */
export function SessionView({ sessionId }: { sessionId: string }) {
  const details = useSession(sessionId);
  const live = useLiveSession(sessionId);
  const navigate = useNavigate();
  const open = useCallback(
    (next: { id: string; project_id: string | null }) =>
      void (next.project_id
        ? navigate({
            to: "/repositories/$id/sessions/$sessionId",
            params: { id: next.project_id, sessionId: next.id },
          })
        : navigate({ to: "/chats/$sessionId", params: { sessionId: next.id } })),
    [navigate],
  );
  return (
    <section aria-labelledby="session-title" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <h1 id="session-title" className="min-w-0 flex-1 truncate font-medium">
          {details.data?.title || t("web.chat.untitled")}
        </h1>
        <BranchSwitcher sessionId={sessionId} />
        {details.data?.kind === "chat" && <MediaButton sessionId={sessionId} />}
        <RunPanel session={live} />
        <ShareButton sessionId={sessionId} />
      </header>
      <Transcript session={live} project={details.data?.kind === "project"} onOpen={open} />
      <Composer session={live} details={details.data} />
    </section>
  );
}
