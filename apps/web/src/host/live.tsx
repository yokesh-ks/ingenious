import { useQueryClient } from "@tanstack/react-query";
import {
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useEffectEvent,
  useMemo,
  useSyncExternalStore,
} from "react";
import { setLanguage } from "@/i18n";
import type { SessionEnvelope } from "@/protocol";
import { useHandshake, useHost } from "./context";
import { type Batch, EventSocket, isSessionEvent, type LinkStatus } from "./events";
import { hostKeys } from "./keys";

const LiveContext = createContext<EventSocket | null>(null);

/** Session events that change what a session list shows. */
const SESSION_LIST_EVENTS = new Set<string>([
  "session_started",
  "session_title",
  "turn_ended",
  "done",
]);

/** Opens the event socket once the handshake succeeds, and feeds the cache. */
export function LiveProvider({
  socket,
  always = false,
  children,
}: {
  socket?: EventSocket;
  /** Open the socket without waiting for the handshake, as a shared page does. */
  always?: boolean;
  children: ReactNode;
}) {
  const host = useHost();
  const handshake = useHandshake();
  const queries = useQueryClient();
  // A new host means a new socket; the old one stops with the effect below.
  const live = useMemo(() => socket ?? new EventSocket({ url: host.socketUrl() }), [socket, host]);
  const ready = always || (handshake.isSuccess && handshake.data.capabilities.has("events"));

  useEffect(() => {
    if (!ready) return;
    live.start();
    return () => live.stop();
  }, [live, ready]);

  useEffect(
    () =>
      live.onBatch(({ messages, reconnected }) => {
        if (reconnected) void queries.invalidateQueries();
        for (const message of messages) {
          if (isSessionEvent(message)) {
            if (SESSION_LIST_EVENTS.has(message.type)) {
              void queries.invalidateQueries({ queryKey: hostKeys.all("sessions") });
            }
          } else if (message.type === "inbox_event") {
            void queries.invalidateQueries({ queryKey: hostKeys.all("inbox") });
          } else if (message.type === "interface_changed") {
            queries.setQueryData(["interface"], message.preferences);
            // The language follows the choice made on any surface (PRD §5.2).
            if (message.preferences.language) void setLanguage(message.preferences.language);
          }
        }
      }),
    [live, queries],
  );

  return <LiveContext.Provider value={live}>{children}</LiveContext.Provider>;
}

export function useLive(): EventSocket {
  const live = useContext(LiveContext);
  if (!live) throw new Error("useLive needs a LiveProvider");
  return live;
}

/** Whether the socket to the host is up. */
export function useLink(): LinkStatus {
  const live = useLive();
  return useSyncExternalStore(
    (notify) => live.onStatus(notify),
    () => live.status,
  );
}

/**
 * Calls `onEvents` with each batch of `sessionId`'s events. After a
 * reconnect it fetches the events it missed from the last sequence number
 * it saw, so nothing is lost.
 */
export function useSessionEvents(
  sessionId: string | undefined,
  onEvents: (events: SessionEnvelope[]) => void,
  lastSeq: () => number,
  options: {
    /** Take every session event on the socket, as a shared page's own socket carries one session. */
    any?: boolean;
    /** Where the events missed while the socket was down are read; the session's own list by default. */
    missedPath?: (after: number) => string;
  } = {},
) {
  const live = useLive();
  const host = useHost();
  const deliver = useEffectEvent(onEvents);
  const lastSeen = useEffectEvent(lastSeq);
  const missedPath = useEffectEvent(
    (after: number) =>
      options.missedPath?.(after) ??
      `/api/sessions/${encodeURIComponent(sessionId ?? "")}/events?after=${after}`,
  );
  const any = options.any ?? false;

  useEffect(() => {
    if (!sessionId) return;
    return live.onBatch((batch: Batch) => {
      const mine = batch.messages.filter(
        (m): m is SessionEnvelope => isSessionEvent(m) && (any || m.session_id === sessionId),
      );
      if (mine.length > 0) deliver(mine);
      if (batch.reconnected) {
        void host
          .get<SessionEnvelope[]>(missedPath(lastSeen()))
          .then((missed) => missed.length > 0 && deliver(missed))
          .catch(() => undefined);
      }
    });
  }, [live, host, sessionId, any]);
}
