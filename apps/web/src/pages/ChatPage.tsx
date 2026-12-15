import { useState } from "react";
import { useModelCatalog } from "@/features/sandbox/hooks/use-model-catalog";
import { useChats } from "@/features/session/hooks/use-project-sessions";
import { useSessionChoices } from "@/features/session/hooks/use-session-choices";
import { SessionPane } from "@/pages/ProjectPage";

/** A chat: a session with no project, working in its scratch folder (PRD §6.2 Chats). */
export default function ChatPage({ sessionId }: { sessionId: string }) {
  const [error, setError] = useState<string | null>(null);
  const { sessions, archived, error: chatsError, reload } = useChats();
  const models = useModelCatalog();
  const { savingMode, savingModel, changeApprovalMode, changeModel } = useSessionChoices(
    sessionId,
    reload,
    setError,
  );
  const active = [...(sessions ?? []), ...archived].find((s) => s.id === sessionId) ?? null;
  const shownError = error ?? chatsError;

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 px-4 py-6">
      {shownError && (
        <p role="alert" className="rounded-md bg-destructive/10 px-3 py-2 text-sm text-destructive">
          {shownError}
        </p>
      )}
      <SessionPane
        key={sessionId}
        projectId={null}
        sessionId={sessionId}
        model={active?.model ?? null}
        catalog={models.catalog}
        approvalMode={active?.approval_mode ?? "ask"}
        onApprovalModeChange={changeApprovalMode}
        savingMode={savingMode}
        onModelChange={changeModel}
        savingModel={savingModel}
        sessionTitle={active?.title ?? ""}
        chatFolder={active?.folder ?? null}
      />
    </div>
  );
}
