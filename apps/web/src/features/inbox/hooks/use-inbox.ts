import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ApprovalDecision, ClientMessage, InboxEvent, ServerMessage } from "@/api/types";
import { sessionSocketUrl } from "@/features/session/hooks/use-session";
import { inboxApi } from "../api/inbox";

interface Options {
  createSocket?: (url: string) => WebSocket;
}

const defaultCreateSocket = (url: string) => new WebSocket(url);

/** Events after which an approval card or question was answered somewhere. */
const ANSWERED = new Set(["approval_resolved", "question_answered"]);

/**
 * The Activity Inbox (PRD 2.0 §8): its events, newest first, kept current as
 * new ones arrive, with the means to read and answer them.
 */
export function useInbox({ createSocket = defaultCreateSocket }: Options = {}) {
  const [events, setEvents] = useState<InboxEvent[]>([]);
  const [error, setError] = useState<string | null>(null);
  const socket = useRef<WebSocket | null>(null);

  const load = useCallback(
    () =>
      inboxApi.list().then(
        (list) => {
          setEvents(list);
          setError(null);
        },
        (err: Error) => setError(err.message),
      ),
    [],
  );

  useEffect(() => {
    load();
    const ws = createSocket(sessionSocketUrl(window.location));
    socket.current = ws;
    ws.onmessage = (message: MessageEvent<string>) => {
      let data: { type?: unknown };
      try {
        data = JSON.parse(message.data) as { type?: unknown };
      } catch {
        return;
      }
      if (data.type === "inbox_event") {
        const { event } = data as Extract<ServerMessage, { type: "inbox_event" }>;
        setEvents((list) => [event, ...list.filter((e) => e.id !== event.id)]);
      } else if (typeof data.type === "string" && ANSWERED.has(data.type)) {
        // The server marks the card's event read; show it.
        load();
      }
    };
    return () => {
      socket.current = null;
      ws.close();
    };
  }, [load, createSocket]);

  const setRead = useCallback((ids: Set<string> | "all") => {
    setEvents((list) =>
      list.map((e) => (ids === "all" || ids.has(e.id) ? { ...e, read: true } : e)),
    );
  }, []);

  const markRead = useCallback(
    async (id: string) => {
      setRead(new Set([id]));
      await inboxApi.markRead(id).catch((err: Error) => setError(err.message));
    },
    [setRead],
  );

  const markAllRead = useCallback(async () => {
    setRead("all");
    await inboxApi.markAllRead().catch((err: Error) => setError(err.message));
  }, [setRead]);

  /** Answers an approval event's card; false when the server can't be reached. */
  const answer = useCallback(
    (event: InboxEvent, decision: ApprovalDecision): boolean => {
      const ws = socket.current;
      if (!ws || ws.readyState !== WebSocket.OPEN || !event.session_id || !event.call_id) {
        return false;
      }
      const message: ClientMessage = {
        type: "answer_approval",
        session_id: event.session_id,
        call_id: event.call_id,
        decision,
      };
      ws.send(JSON.stringify(message));
      void markRead(event.id);
      return true;
    },
    [markRead],
  );

  const unread = useMemo(() => events.filter((e) => !e.read).length, [events]);

  return { events, unread, error, markRead, markAllRead, answer };
}
