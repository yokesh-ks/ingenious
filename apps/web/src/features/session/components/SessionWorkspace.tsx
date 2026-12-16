import { type ReactNode, useMemo } from "react";
import type { ApprovalDecision, QuestionAnswer, ReplyRating, SkillSource } from "@/api/types";
import type { ShareSource } from "@/features/chat/model/share";
import type { SendOptions } from "@/features/session/hooks/use-session";
import type { SessionState } from "@/features/session/session-reducer";
import { undoTarget } from "@/features/session/undo";
import { t } from "@/i18n";
import Composer from "./Composer";
import SessionView from "./SessionView";

interface SessionWorkspaceProps {
  state: SessionState;
  connected: boolean;
  onSend: (text: string, options?: SendOptions) => boolean;
  onStop: () => void;
  onAnswerApproval: (callId: string, decision: ApprovalDecision, folder?: SkillSource) => void;
  onAnswerQuestion?: (callId: string, answers: QuestionAnswer[]) => void;
  /** The user's rating of each turn's reply, by turn number. */
  ratings?: Record<number, ReplyRating>;
  onRate?: (turn: number, rating: ReplyRating | null) => void;
  /** Whether older events exist that are not loaded yet. */
  hasOlder?: boolean;
  loadingOlder?: boolean;
  onLoadOlder?: () => void;
  /** The project whose files the composer's `@` mentions offer. */
  projectId?: string;
  /** The session whose skills the composer's `/` list offers. */
  sessionId?: string;
  /** Project and session names a shared reply carries. */
  shareSource?: ShareSource;
  /** A row directly above the composer, as wide as it is. */
  composerBar?: ReactNode;
  /** Controls at the left of the composer's bottom row. */
  startControls?: ReactNode;
  /** Controls at the right of the composer's bottom row. */
  endControls?: ReactNode;
  /** Opens the model list for the composer's `/model` command. */
  onModelCommand?: () => boolean;
  /** False when the project is known not to be a git repository. */
  gitRepository?: boolean;
  /** Offers the quick-answer toggle, as a chat's composer does. */
  quickAnswer?: boolean;
  /** Why the session's model cannot be sent images, if it cannot. */
  imagesUnsupported?: string | null;
  /** Exports the transcript for the composer's `/export` command. */
  onExportCommand?: () => boolean;
  /** Compacts the session for the composer's `/compact` command. */
  onCompactCommand?: () => boolean;
  /** Undoes the last message, for the composer's `/undo` command and the
   * message's Undo action. Without it neither is offered. */
  onUndo?: () => boolean;
  /** A line under the composer, such as the session's metrics. */
  footer?: ReactNode;
  /** Wraps the conversation, such as in the session's view tabs; it
   * receives the chat view and returns what to show above the composer. */
  frame?: (chat: ReactNode) => ReactNode;
}

/** One session: the conversation and the composer. */
export default function SessionWorkspace({
  state,
  connected,
  onSend,
  onStop,
  onAnswerApproval,
  onAnswerQuestion,
  ratings,
  onRate,
  hasOlder,
  loadingOlder,
  onLoadOlder,
  projectId,
  sessionId,
  shareSource,
  composerBar,
  startControls,
  endControls,
  onModelCommand,
  gitRepository,
  quickAnswer,
  imagesUnsupported,
  onExportCommand,
  onCompactCommand,
  onUndo,
  footer,
  frame = (chat) => chat,
}: SessionWorkspaceProps) {
  const undo = useMemo(() => undoTarget(state), [state]);
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      {!connected && (
        <p role="status" className="text-center text-xs text-muted-foreground">
          {t("session.sessionWorkspace.connectingToTheIngeniousServer")}
        </p>
      )}
      <div className="flex min-h-0 flex-1">
        {frame(
          <SessionView
            messages={state.messages}
            turns={state.turns}
            running={state.running}
            error={state.error}
            onAnswerApproval={onAnswerApproval}
            onAnswerQuestion={onAnswerQuestion}
            ratings={ratings}
            onRate={onRate}
            hasOlder={hasOlder}
            loadingOlder={loadingOlder}
            onLoadOlder={onLoadOlder}
            shareSource={shareSource}
            undo={onUndo ? undo : undefined}
            onUndo={onUndo}
          />,
        )}
      </div>
      <div className="flex flex-col gap-2">
        {composerBar && <div className="mx-auto w-full max-w-3xl">{composerBar}</div>}
        <Composer
          onSend={onSend}
          busy={state.running}
          onStop={onStop}
          projectId={projectId}
          sessionId={sessionId}
          focusOnMount
          startControls={startControls}
          endControls={endControls}
          onModelCommand={onModelCommand}
          gitRepository={gitRepository}
          quickAnswer={quickAnswer}
          imagesUnsupported={imagesUnsupported}
          onExportCommand={onExportCommand}
          onCompactCommand={onCompactCommand}
          onUndoCommand={onUndo}
          undoBlocked={undo.reason}
        />
        {footer}
      </div>
    </div>
  );
}
