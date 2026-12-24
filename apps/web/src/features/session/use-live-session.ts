import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { useHost, useLive, useSessionEvents } from "@/host";
import type {
  ApprovalDecision,
  FileChange,
  ImageAttachment,
  QuestionAnswer,
  SessionEnvelope,
  SkillSource,
} from "@/protocol";
import { sessionPaths, sharedPaths } from "./api";
import { emptySession, sessionReducer } from "./reducer";
import { EventStore, PAGE_SIZE, startAtTurn } from "./store";

/**
 * One open session: its newest page of events on open, older pages on
 * request, what was missed after a reconnect, and live events as they come
 * (already gathered into one batch per frame by the event socket).
 */
export function useLiveSession(sessionId: string, options: { shared?: boolean } = {}) {
  const shared = options.shared ?? false;
  const paths = shared ? sharedPaths : sessionPaths;
  const host = useHost();
  const live = useLive();
  const [state, dispatch] = useReducer(sessionReducer, emptySession);
  const store = useRef(new EventStore());
  const [loaded, setLoaded] = useState(false);
  const [hasOlder, setHasOlder] = useState(false);
  const [loadingOlder, setLoadingOlder] = useState(false);
  // A copy of the raw log for views that fold it themselves.
  const [log, setLog] = useState<SessionEnvelope[]>([]);

  const ingest = useCallback((events: SessionEnvelope[]) => {
    const merged = store.current.merge(events);
    if (merged.type !== "nothing") setLog([...store.current.events]);
    if (merged.type === "appended") {
      dispatch({ kind: "events", events: store.current.events.slice(merged.from) });
    } else if (merged.type === "inserted") {
      dispatch({ kind: "reset", events: store.current.events });
    }
  }, []);

  // Listen first, so nothing sent while the first page loads is lost.
  useSessionEvents(sessionId, ingest, () => store.current.lastSeq, {
    any: shared,
    missedPath: (after) => paths.events(sessionId, `after=${after}`),
  });

  // Views mount this once per session (keyed by its id), so the first page loads once.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const page = await host.get<SessionEnvelope[]>(
          paths.events(sessionId, `limit=${PAGE_SIZE}`),
        );
        if (cancelled) return;
        const full = page.length >= PAGE_SIZE;
        ingest(full ? startAtTurn(page) : page);
        setHasOlder(full);
        if (full && !shared) {
          // Files changed before the first loaded event come from the host's list.
          const files = await host
            .get<FileChange[]>(sessionPaths.changes(sessionId))
            .catch(() => null);
          if (!cancelled && files) dispatch({ kind: "changes", files });
        }
      } catch (error) {
        if (!cancelled) dispatch({ kind: "local-error", message: (error as Error).message });
      } finally {
        if (!cancelled) setLoaded(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [host, sessionId, ingest, paths, shared]);

  const loadOlder = useCallback(async () => {
    const before = store.current.firstSeq;
    if (before === null || !hasOlder || loadingOlder) return;
    setLoadingOlder(true);
    try {
      const page = await host.get<SessionEnvelope[]>(
        paths.events(sessionId, `before=${before}&limit=${PAGE_SIZE}`),
      );
      const full = page.length >= PAGE_SIZE;
      ingest(full ? startAtTurn(page) : page);
      setHasOlder(full);
    } finally {
      setLoadingOlder(false);
    }
  }, [host, sessionId, hasOlder, loadingOlder, ingest, paths]);

  /** Sends a message; it shows when the host echoes it. Sent while a turn runs, it steers that turn. */
  const send = useCallback(
    (message: { text: string; tools?: boolean; skill?: string; images?: ImageAttachment[] }) => {
      dispatch({ kind: "sent" });
      live.send({
        type: "send_message",
        session_id: sessionId,
        text: message.text,
        tools: message.tools ?? true,
        ...(message.skill ? { skill: message.skill } : {}),
        ...(message.images?.length ? { images: message.images } : {}),
      });
    },
    [live, sessionId],
  );

  const answerApproval = useCallback(
    (callId: string, decision: ApprovalDecision, skillFolder: SkillSource | null = null) =>
      live.send({
        type: "answer_approval",
        session_id: sessionId,
        call_id: callId,
        decision,
        ...(skillFolder ? { skill_folder: skillFolder } : {}),
      }),
    [live, sessionId],
  );

  const answerQuestion = useCallback(
    (callId: string, answers: QuestionAnswer[]) =>
      live.send({ type: "answer_question", session_id: sessionId, call_id: callId, answers }),
    [live, sessionId],
  );

  const stop = useCallback(
    () => live.send({ type: "interrupt", session_id: sessionId }),
    [live, sessionId],
  );

  return {
    sessionId,
    state,
    /** The loaded part of the raw log, in order. */
    events: log,
    loaded,
    hasOlder,
    loadingOlder,
    loadOlder,
    send,
    answerApproval,
    answerQuestion,
    stop,
  };
}

export type LiveSession = ReturnType<typeof useLiveSession>;
