import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import { api, type FolderSource } from "@/api/client";
import type {
  ApprovalMode,
  GitStatus,
  ProjectAgents,
  SessionModel,
  SessionWorktree,
} from "@/api/types";
import SessionMetrics from "@/features/chat/components/SessionMetrics";
import GitBadge from "@/features/git/components/GitBadge";
import PullRequestBadge from "@/features/git/components/PullRequestBadge";
import WorktreeBadge from "@/features/git/components/WorktreeBadge";
import { useGitStatus } from "@/features/git/hooks/use-git-status";
import { usePullRequest } from "@/features/git/hooks/use-pull-request";
import RemoteSessionBadge from "@/features/remote/components/RemoteSessionBadge";
import { useSessionRemote } from "@/features/remote/hooks/use-session-remote";
import AgentPicker from "@/features/sandbox/components/AgentPicker";
import ApprovalModePicker from "@/features/sandbox/components/ApprovalModePicker";
import ModelPicker from "@/features/sandbox/components/ModelPicker";
import { NoProviderPrompt } from "@/features/sandbox/components/NewSessionForm";
import SandboxBadge from "@/features/sandbox/components/SandboxBadge";
import SandboxSettings from "@/features/sandbox/components/SandboxSettings";
import { useModelCatalog } from "@/features/sandbox/hooks/use-model-catalog";
import { useProjectAgents } from "@/features/sandbox/hooks/use-project-agents";
import { useSandbox } from "@/features/sandbox/hooks/use-sandbox";
import ProjectPicker from "@/features/session/components/ProjectPicker";
import { SessionIndicator } from "@/features/session/components/SessionIndicator";
import { useSessionView } from "@/features/session/components/SessionTabs";
import SessionWorkspace from "@/features/session/components/SessionWorkspace";
import { exportTranscript } from "@/features/session/export-transcript";
import { useApprovalNotification } from "@/features/session/hooks/use-approval-notification";
import { useProject } from "@/features/session/hooks/use-project";
import { useProjectSessions } from "@/features/session/hooks/use-project-sessions";
import { useReplyRatings } from "@/features/session/hooks/use-reply-ratings";
import { useSession } from "@/features/session/hooks/use-session";
import { useSessionChoices } from "@/features/session/hooks/use-session-choices";
import { imagesUnsupported } from "@/features/session/images";
import { hasPendingCard } from "@/features/session/session-indicator";
import type { TurnRecord } from "@/features/session/session-reducer";
import ShareSessionButton from "@/features/share/components/ShareSessionButton";
import StatisticsView from "@/features/stats/components/StatisticsView";
import TrajectoryView from "@/features/trajectory/components/TrajectoryView";
import WorkspacePanel, {
  type WorkspacePanelControl,
} from "@/features/workspace-panel/components/WorkspacePanel";
import { useOpenedBrowser } from "@/features/workspace-panel/hooks/use-opened-browser";
import { useOpenedPreviews } from "@/features/workspace-panel/hooks/use-opened-previews";
import { t } from "@/i18n";
import { type FileTarget, OpenFileContext } from "@/lib/open-file";
import { OpenPreviewContext } from "@/lib/open-preview";
import { navigate } from "@/lib/router";

/** Changes whenever a step settles or a turn starts or ends, so the
 * metrics reload then and not on every streamed chunk. */
function metricsKey(turns: TurnRecord[]): string {
  const last = turns[turns.length - 1];
  return last ? `${turns.length}:${last.status}:${last.steps}` : "0";
}

interface ProjectPageProps {
  projectId: string;
  /** The session to show; `null` opens the most recent one. */
  sessionId: string | null;
}

/**
 * The git branch and status above the composer of a project's session, the
 * pull request opened from it, and the worktree it works in when it has its
 * own.
 */
function ProjectComposerBar({
  projectId,
  status,
  sessionId,
  worktree,
  pullRequest,
}: {
  projectId: string;
  status: GitStatus | null;
  sessionId: string;
  worktree: SessionWorktree | null;
  /** The pull request opened from the session, and why it could not be refreshed. */
  pullRequest: ReturnType<typeof usePullRequest>;
}) {
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between gap-2">
        <ProjectPicker projectId={projectId} />
        <div className="flex min-w-0 items-center gap-2">
          <PullRequestBadge pullRequest={pullRequest.pullRequest} error={pullRequest.error} />
          <GitBadge status={status} />
        </div>
      </div>
      {worktree && <WorktreeBadge sessionId={sessionId} worktree={worktree} />}
    </div>
  );
}

/**
 * An open session: header, chat and the workspace panel. A chat (`projectId`
 * `null`) has no project, so no branch or project picker, and its panel
 * browses its scratch folder. A session in its own worktree shows that
 * worktree's branch and files, not the project's working copy.
 */
export function SessionPane({
  projectId,
  sessionId,
  model,
  catalog,
  approvalMode,
  onApprovalModeChange,
  savingMode,
  onModelChange,
  savingModel,
  sessionTitle,
  chatFolder = null,
  agent = null,
  agents = null,
  onAgentChange,
  savingAgent = false,
  worktree = null,
}: {
  projectId: string | null;
  sessionId: string;
  /** A chat's scratch folder, shown in its workspace panel. */
  chatFolder?: string | null;
  /** The session's own git worktree, when it works in one. */
  worktree?: SessionWorktree | null;
  model: SessionModel | null;
  catalog: ReturnType<typeof useModelCatalog>["catalog"];
  approvalMode: ApprovalMode;
  onApprovalModeChange: (mode: ApprovalMode) => void;
  savingMode: boolean;
  onModelChange: (model: SessionModel) => void;
  savingModel: boolean;
  sessionTitle: string;
  /** The project agent the session acts as; `null` for the default agent. */
  agent?: string | null;
  /** The project's agents, for the composer's agent menu; `null` in a chat. */
  agents?: ProjectAgents | null;
  onAgentChange?: (agent: string | null) => void;
  savingAgent?: boolean;
}) {
  const { project } = useProject(projectId);
  const { sandbox } = useSandbox(sessionId);
  // A session that runs on another machine (PRD §6.2 Remote execution).
  const { remote, reload: reloadRemote } = useSessionRemote(sessionId);
  // A chat, or a session in its own worktree, works in a folder of its own.
  const folder = useMemo<FolderSource>(
    () => (projectId !== null && worktree === null ? projectId : { session: sessionId }),
    [projectId, sessionId, worktree],
  );
  const git = useGitStatus(projectId === null ? null : folder);
  const pullRequest = usePullRequest(projectId === null ? null : sessionId);
  const {
    state,
    events,
    connected,
    loaded,
    hasOlder,
    loadingOlder,
    loadOlder,
    send,
    stop,
    revertAll,
    answerApproval,
    answerQuestion,
  } = useSession(sessionId);
  const [modelMenuOpen, setModelMenuOpen] = useState(false);
  /** Where `/model` was typed, for focus to return to. */
  const modelMenuReturn = useRef<HTMLElement | null>(null);
  const { ratings, rate } = useReplyRatings(sessionId);
  /** Why `/model` cannot open the model list; `null` when it can. */
  function modelBlockedReason(): string | null {
    if (state.running) return t("pages.projectPage.modelBusy");
    if (savingModel) return t("pages.projectPage.modelSaving");
    if (!catalog) return t("pages.projectPage.modelsNotLoaded");
    if (!(model ?? catalog.default)) return t("pages.projectPage.noModel");
    return null;
  }
  /** `/model`: opens the composer's model list, when the model can change. */
  function openModelMenu(): boolean {
    const reason = modelBlockedReason();
    if (reason) {
      toast.info(reason);
      return false;
    }
    modelMenuReturn.current = document.activeElement as HTMLElement | null;
    setModelMenuOpen(true);
    return true;
  }
  /** `/export`: downloads the transcript, even while a turn runs. */
  function exportSession(): boolean {
    exportTranscript(sessionId).catch((err: Error) =>
      toast.error(t("pages.projectPage.couldNotExport", { error: err.message })),
    );
    return true;
  }
  /** `/compact`: summarises the conversation so far, between turns. */
  function compactSession(): boolean {
    if (state.running) {
      toast.info(t("pages.projectPage.compactAfterTurn"));
      return false;
    }
    toast.promise(api.compactSession(sessionId), {
      loading: t("pages.projectPage.compacting"),
      success: t("session.reducer.compacted"),
      error: (err: Error) => t("pages.projectPage.couldNotCompact", { error: err.message }),
    });
    return true;
  }
  /** `/undo` and a message's Undo action: takes back the last message,
   * between turns. The server says why when it cannot. */
  function undoMessage(): boolean {
    api
      .undoMessage(sessionId)
      .catch((err: Error) =>
        toast.error(t("pages.projectPage.couldNotUndo", { error: err.message })),
      );
    return true;
  }
  function returnFromModelMenu(event: Event) {
    if (!modelMenuReturn.current) return;
    event.preventDefault();
    modelMenuReturn.current.focus();
    modelMenuReturn.current = null;
  }
  const panel = useRef<WorkspacePanelControl>(null);
  const openFile = useCallback((target: FileTarget) => panel.current?.openFile(target), []);
  const openPreview = useCallback(
    (port: number, page?: string) => panel.current?.openPreview(port, page),
    [],
  );
  // The agent's preview_open opens the Preview tab (PRD §6.2 Workspace panel).
  useOpenedPreviews(sessionId, events, loaded, openPreview);
  // The agent's first browser tool call opens the Browser tab.
  const openBrowser = useCallback(() => panel.current?.openBrowser(), []);
  useOpenedBrowser(sessionId, events, loaded, openBrowser);
  const [view] = useSessionView();
  // The list lives in the chat view; don't let it reopen on coming back.
  useEffect(() => {
    if (view !== "chat") setModelMenuOpen(false);
  }, [view]);
  const lastTurnRef = useRef<TurnRecord | null>(null);
  const notifiedTurnRef = useRef<number | null>(null);

  // Browser notification for turn completion/failure
  useEffect(() => {
    const lastTurn = state.turns[state.turns.length - 1];
    const prevTurn = lastTurnRef.current;

    if (!lastTurn || lastTurn.status === "running") {
      lastTurnRef.current = lastTurn;
      return;
    }

    // Only notify on status change to completed or failed
    if (
      prevTurn &&
      prevTurn.turn === lastTurn.turn &&
      prevTurn.status !== "running" &&
      prevTurn.status === lastTurn.status
    ) {
      return;
    }

    if (lastTurn.status === "completed" || lastTurn.status === "failed") {
      // Check if tab is in background
      if (document.visibilityState === "hidden" && "Notification" in window) {
        if (Notification.permission === "granted" && project?.name) {
          const message = turnMessage(project.name, lastTurn.status);
          new Notification(t("app.name"), { body: message, tag: `turn-${lastTurn.turn}` });
          notifiedTurnRef.current = lastTurn.turn;
        } else if (Notification.permission !== "denied" && project?.name) {
          // Request permission for future turns
          Notification.requestPermission().then((permission) => {
            if (permission === "granted" && document.visibilityState === "hidden") {
              const message = turnMessage(project.name, lastTurn.status);
              new Notification(t("app.name"), { body: message, tag: `turn-${lastTurn.turn}` });
              notifiedTurnRef.current = lastTurn.turn;
            }
          });
        }
      }
    }

    lastTurnRef.current = lastTurn;
  }, [state.turns, project?.name]);

  // Handle race condition: if project loads after a turn completed,
  // notify for that turn if it hasn't been notified yet.
  useEffect(() => {
    if (!project?.name) return;
    const lastTurn = state.turns[state.turns.length - 1];
    if (!lastTurn || lastTurn.status === "running") return;
    if (notifiedTurnRef.current === lastTurn.turn) return;

    if (
      (lastTurn.status === "completed" || lastTurn.status === "failed") &&
      document.visibilityState === "hidden" &&
      "Notification" in window &&
      Notification.permission === "granted"
    ) {
      const message = turnMessage(project.name, lastTurn.status);
      new Notification(t("app.name"), { body: message, tag: `turn-${lastTurn.turn}` });
      notifiedTurnRef.current = lastTurn.turn;
    }
  }, [project?.name, state.turns]);

  useApprovalNotification(state.messages, project?.name);
  const awaitingApproval = useMemo(() => hasPendingCard(state.messages), [state.messages]);

  return (
    <OpenFileContext.Provider value={openFile}>
      <OpenPreviewContext.Provider value={openPreview}>
        <div className="flex min-h-0 flex-1 gap-4">
          <div className="flex min-w-0 flex-1 flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
              <div className="flex min-w-0 items-center gap-3">
                <SessionIndicator
                  running={state.running}
                  awaitingApproval={awaitingApproval}
                  connected={connected}
                  className="size-4"
                />
                <RemoteSessionBadge
                  sessionId={sessionId}
                  remote={remote}
                  running={state.running}
                  onResumed={reloadRemote}
                />
                <SandboxBadge sandbox={sandbox} />
              </div>
              <div className="flex items-center gap-1">
                {sandbox && <SandboxSettings sandbox={sandbox} sessionId={sessionId} />}
                <ShareSessionButton sessionId={sessionId} />
              </div>
            </div>
            {view === "chat" && (
              <SessionWorkspace
                state={state}
                connected={connected}
                projectId={projectId ?? undefined}
                sessionId={sessionId}
                onSend={send}
                onStop={stop}
                onAnswerApproval={answerApproval}
                onAnswerQuestion={answerQuestion}
                ratings={ratings}
                onRate={rate}
                hasOlder={hasOlder}
                loadingOlder={loadingOlder}
                onLoadOlder={loadOlder}
                shareSource={
                  project
                    ? {
                        project: project.name,
                        session: sessionTitle || t("pages.projectPage.untitledSession"),
                      }
                    : undefined
                }
                footer={
                  <SessionMetrics sessionId={sessionId} refreshKey={metricsKey(state.turns)} />
                }
                composerBar={
                  projectId && (
                    <ProjectComposerBar
                      projectId={projectId}
                      status={git.status}
                      sessionId={sessionId}
                      worktree={worktree}
                      pullRequest={pullRequest}
                    />
                  )
                }
                startControls={
                  <>
                    <ApprovalModePicker
                      mode={approvalMode}
                      onChange={onApprovalModeChange}
                      saving={savingMode}
                    />
                    {onAgentChange && (
                      <AgentPicker
                        agent={agent}
                        agents={agents}
                        onChange={onAgentChange}
                        disabled={savingAgent || state.running}
                      />
                    )}
                  </>
                }
                endControls={
                  <ModelPicker
                    model={model}
                    catalog={catalog}
                    onChange={onModelChange}
                    disabled={savingModel || state.running}
                    open={modelMenuOpen}
                    onOpenChange={setModelMenuOpen}
                    onCloseAutoFocus={returnFromModelMenu}
                  />
                }
                onModelCommand={openModelMenu}
                gitRepository={projectId !== null && !git.error}
                quickAnswer={projectId === null}
                imagesUnsupported={imagesUnsupported(model, catalog)}
                onExportCommand={exportSession}
                onCompactCommand={compactSession}
                onUndo={undoMessage}
              />
            )}
            {view === "trajectory" && (
              <TrajectoryView
                events={events}
                loaded={loaded}
                hasOlder={hasOlder}
                loadingOlder={loadingOlder}
                onLoadOlder={loadOlder}
              />
            )}
            {view === "statistics" && (
              <StatisticsView
                sessionId={sessionId}
                refreshKey={metricsKey(state.turns)}
                events={events}
                hasOlder={hasOlder}
                loadingOlder={loadingOlder}
                onLoadOlder={loadOlder}
              />
            )}
          </div>
          <WorkspacePanel
            key={worktree ? `${sessionId}:worktree` : sessionId}
            folder={folder}
            folderPath={worktree?.path ?? chatFolder ?? ""}
            changes={projectId !== null}
            sessionId={sessionId}
            changedFiles={state.changedFiles}
            onRevertAll={revertAll}
            busy={state.running}
            control={panel}
            log={{ events, hasOlder, loadingOlder, onLoadOlder: loadOlder }}
          />
        </div>
      </OpenPreviewContext.Provider>
    </OpenFileContext.Provider>
  );
}

/** A finished turn's desktop notification text. */
function turnMessage(project: string, status: string): string {
  return t(
    status === "completed" ? "pages.projectPage.turnCompleted" : "pages.projectPage.turnFailed",
    {
      project,
    },
  );
}

export default function ProjectPage({ projectId, sessionId }: ProjectPageProps) {
  const [error, setError] = useState<string | null>(null);
  const { sessions, error: sessionsError, reload } = useProjectSessions(projectId);
  const models = useModelCatalog();
  const { savingMode, savingModel, savingAgent, changeApprovalMode, changeModel, changeAgent } =
    useSessionChoices(sessionId, reload, setError);
  const active = sessions?.find((s) => s.id === sessionId) ?? null;
  const agents = useProjectAgents(projectId);
  // A broken agent file is reported once each time the project opens.
  useEffect(() => {
    const problems = agents?.problems ?? [];
    if (problems.length === 0) return;
    toast.warning(
      problems.length === 1
        ? t("pages.projectPage.agentFileUnreadable")
        : t("pages.projectPage.agentFilesUnreadable", { count: problems.length }),
      {
        id: `agent-problems-${projectId}`,
        description: problems.map((p) => `${p.path}: ${p.error}`).join("\n"),
        duration: 10_000,
      },
    );
  }, [agents, projectId]);
  // Guards against creating a second first session when the effect below
  // runs again before the first request returns.
  const creating = useRef(false);
  // A catalog that failed to load counts as known: the server then gives the
  // reason when the session is created.
  const catalogKnown = models.catalog !== null || models.error !== null;
  const noProvider = models.catalog !== null && models.catalog.default === null;

  // With no session chosen, open the most recent one, or start the first.
  useEffect(() => {
    if (sessionId !== null || sessions === null) return;
    const open = (id: string) =>
      navigate(`/projects/${projectId}/sessions/${id}`, { replace: true });
    if (sessions.length > 0) {
      open(sessions[0].id);
      return;
    }
    // Wait to learn whether a first session can start at all.
    if (!catalogKnown || noProvider) return;
    if (creating.current) return;
    creating.current = true;
    api.createSession(projectId).then(
      (created) => {
        reload();
        open(created.id);
      },
      (err: Error) => {
        creating.current = false;
        setError(err.message);
      },
    );
  }, [projectId, sessionId, sessions, reload, catalogKnown, noProvider]);

  const shownError = error ?? sessionsError;

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 px-4 py-6">
      {shownError && (
        <p role="alert" className="rounded-md bg-destructive/10 px-3 py-2 text-sm text-destructive">
          {shownError}
        </p>
      )}
      {!sessionId && noProvider && sessions?.length === 0 ? (
        <div className="flex min-w-0 flex-1 items-start justify-center">
          <NoProviderPrompt />
        </div>
      ) : (
        // Wait for the list, which says whether the session has its own worktree.
        sessionId &&
        (sessions !== null || sessionsError !== null) && (
          <SessionPane
            key={sessionId}
            projectId={projectId}
            sessionId={sessionId}
            model={active?.model ?? null}
            catalog={models.catalog}
            approvalMode={active?.approval_mode ?? "ask"}
            onApprovalModeChange={changeApprovalMode}
            savingMode={savingMode}
            onModelChange={changeModel}
            savingModel={savingModel}
            sessionTitle={active?.title ?? ""}
            agent={active?.agent ?? null}
            agents={agents}
            onAgentChange={changeAgent}
            savingAgent={savingAgent}
            worktree={active?.worktree ?? null}
          />
        )
      )}
    </div>
  );
}
