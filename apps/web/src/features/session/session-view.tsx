import { useNavigate } from "@tanstack/react-router";
import { PanelRight } from "lucide-react";
import { useCallback, useState } from "react";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { t } from "@/i18n";
import { useSession } from "./api";
import { BranchSwitcher } from "./branches";
import { Composer } from "./composer/composer";
import { MediaButton } from "./media";
import { RunPanel } from "./run-panel";
import { ShareButton } from "./share";
import { Transcript } from "./transcript/transcript";
import { useLiveSession } from "./use-live-session";
import { StatsView } from "../insights/stats-view";
import { TrajectoryView } from "../insights/trajectory-view";
import { WorkspacePanel } from "../workspace/panel";

const VIEWS = ["chat", "trajectory", "statistics"] as const;
type View = (typeof VIEWS)[number];

/** One session: its title and controls, the live transcript and the composer. */
export function SessionView({ sessionId }: { sessionId: string }) {
  const details = useSession(sessionId);
  const live = useLiveSession(sessionId);
  const navigate = useNavigate();
  const [workspace, setWorkspace] = useState(false);
  const [view, setView] = useState<View>("chat");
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
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          aria-label={t("web.session.view")}
          value={view}
          onValueChange={(next) => next && setView(next as View)}
        >
          {VIEWS.map((name) => (
            <ToggleGroupItem key={name} value={name} className="px-2.5 text-xs">
              {t(`session.sessionTabs.${name}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <BranchSwitcher sessionId={sessionId} />
        {details.data?.kind === "chat" && <MediaButton sessionId={sessionId} />}
        <RunPanel session={live} />
        <ShareButton sessionId={sessionId} />
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-pressed={workspace}
          aria-label={workspace ? t("workspace.panel.close") : t("workspace.panel.open")}
          onClick={() => setWorkspace((w) => !w)}
        >
          <PanelRight aria-hidden className="size-4" />
        </Button>
      </header>
      <div className="flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
          {view === "chat" ? (
            <>
              <Transcript session={live} project={details.data?.kind === "project"} onOpen={open} />
              <Composer session={live} details={details.data} />
            </>
          ) : view === "trajectory" ? (
            <TrajectoryView session={live} />
          ) : (
            <StatsView session={live} />
          )}
        </div>
        {workspace && (
          <WorkspacePanel
            base={`/api/sessions/${encodeURIComponent(sessionId)}`}
            sessionId={sessionId}
            browser={{
              controlled: live.state.browser.controlled,
              using: live.state.browser.running.length > 0,
            }}
          />
        )}
      </div>
    </section>
  );
}
