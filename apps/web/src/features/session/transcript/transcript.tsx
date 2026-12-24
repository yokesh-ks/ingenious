import { useMemo } from "react";
import { DotMatrix } from "@/components/ai-elements/dot-matrix";
import { Button } from "@/components/ui/button";
import { VirtualList } from "@/components/virtual-list/virtual-list";
import { number, t } from "@/i18n";
import type { LiveSession } from "../use-live-session";
import { TranscriptContext, type TranscriptInfo } from "./context";
import { type Answers, ItemRow } from "./rows";

type Row =
  | { kind: "older" }
  | { kind: "item"; index: number }
  | { kind: "failure"; message: string }
  | { kind: "working" };

/**
 * A session's transcript: every item in a virtual list that keeps to the
 * newest line while it streams, earlier pages on request, and the turn's
 * state at the end.
 */
export function Transcript({
  session,
  readOnly = false,
  project = false,
  onOpen,
  emptyText,
}: {
  session: LiveSession;
  readOnly?: boolean;
  project?: boolean;
  onOpen?: (session: { id: string; project_id: string | null }) => void;
  /** What an empty transcript says. */
  emptyText?: string;
}) {
  const { state, loaded, hasOlder, loadingOlder, loadOlder } = session;
  const rows = useMemo<Row[]>(() => {
    const list: Row[] = [];
    if (hasOlder) list.push({ kind: "older" });
    for (let i = 0; i < state.items.length; i++) list.push({ kind: "item", index: i });
    if (state.error && !state.running) list.push({ kind: "failure", message: state.error });
    if (state.running) list.push({ kind: "working" });
    return list;
  }, [state.items.length, state.error, state.running, hasOlder]);
  const info = useMemo<TranscriptInfo>(
    () => ({
      sessionId: session.sessionId,
      readOnly,
      project,
      userSeqs: state.userSeqs,
      open: onOpen ?? (() => undefined),
    }),
    [session.sessionId, readOnly, project, state.userSeqs, onOpen],
  );
  const answers: Answers = readOnly
    ? {}
    : { onApproval: session.answerApproval, onQuestion: session.answerQuestion };

  if (loaded && state.items.length === 0 && !state.running) {
    return (
      <div className="grid flex-1 place-items-center p-8 text-center text-sm text-ink-muted">
        {state.error ?? emptyText ?? t("session.sessionView.noMessagesYetSendA")}
      </div>
    );
  }
  return (
    <TranscriptContext.Provider value={info}>
      <VirtualList
        items={rows}
        className="flex-1"
        label={t("session.sessionView.session")}
        stickToEnd
        estimateSize={56}
        getKey={(row) =>
          row.kind === "item" ? (state.items[row.index]?.id ?? row.index) : row.kind
        }
        renderItem={(row) => (
          <div className="mx-auto w-full max-w-3xl px-4 py-1.5">
            {row.kind === "older" && (
              <div className="flex justify-center py-2">
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={loadingOlder}
                  onClick={() => void loadOlder()}
                >
                  {loadingOlder
                    ? t("session.sessionView.loadingEarlierMessages")
                    : t("session.sessionView.loadEarlierMessages")}
                </Button>
              </div>
            )}
            {row.kind === "item" && state.items[row.index] && (
              <ItemRow
                item={state.items[row.index] as NonNullable<(typeof state.items)[number]>}
                answers={answers}
              />
            )}
            {row.kind === "failure" && (
              <div
                role="alert"
                className="rounded-lg border border-fault/40 bg-fault-wash px-3 py-2 text-sm"
              >
                <p className="font-medium text-fault">{t("chat.failureRow.thisTurnFailed")}</p>
                <p className="mt-0.5 text-ink-muted">{row.message}</p>
              </div>
            )}
            {row.kind === "working" && (
              <p role="status" className="flex items-center gap-2 py-1 text-sm text-ink-muted">
                <DotMatrix
                  state="thinking"
                  label={t("session.sessionIndicator.thinking")}
                  className="size-4"
                />
                {state.queued !== null
                  ? t("chat.turnControl.waitingForLocalModel", { position: number(state.queued) })
                  : t("session.sessionView.ingeniousIsThinking")}
              </p>
            )}
          </div>
        )}
      />
    </TranscriptContext.Provider>
  );
}
