import { useCallback, useEffect, useRef, useState } from "react";
import type { ClientMessage, ServerMessage } from "@/api/types";
import { sessionSocketUrl } from "@/features/session/hooks/use-session";

/** The page the agent's browser shows: its address and a JPEG frame. */
export interface BrowserFrame {
  url: string;
  /** Base64-encoded JPEG. */
  data: string;
}

interface Options {
  createSocket?: (url: string) => WebSocket;
}

const defaultCreateSocket = (url: string) => new WebSocket(url);

/**
 * Watches a session's browser while `watching` is true (PRD §6.2 Workspace
 * panel): a socket of its own attaches to the session, and its frames
 * arrive as the page changes. Closing the socket stops watching; the agent
 * and its browser go on.
 */
export function useBrowserView(
  sessionId: string,
  watching: boolean,
  { createSocket = defaultCreateSocket }: Options = {},
) {
  // Kept with its session, so another session starts blank.
  const [shown, setShown] = useState<{ session: string; frame: BrowserFrame } | null>(null);
  const frame = shown?.session === sessionId ? shown.frame : null;
  const socket = useRef<WebSocket | null>(null);

  useEffect(() => {
    if (!watching) return;
    const opened = createSocket(sessionSocketUrl(window.location));
    socket.current = opened;
    opened.onopen = () => {
      const attach: ClientMessage = { type: "browser_attach", session_id: sessionId };
      opened.send(JSON.stringify(attach));
    };
    opened.onmessage = (message: MessageEvent<string>) => {
      try {
        const data = JSON.parse(message.data) as ServerMessage | { type: string };
        if (data.type !== "browser_frame") return;
        const sent = data as Extract<ServerMessage, { type: "browser_frame" }>;
        if (sent.session_id === sessionId) {
          setShown({ session: sessionId, frame: { url: sent.url, data: sent.data } });
        }
      } catch {
        // Not a message this view reads.
      }
    };
    return () => {
      socket.current = null;
      opened.close();
    };
  }, [sessionId, watching, createSocket]);

  /** Sends `message` on the view's socket, once it is open. */
  const send = useCallback((message: ClientMessage) => {
    const open = socket.current;
    if (open && open.readyState === 1) open.send(JSON.stringify(message));
  }, []);

  return { frame, send };
}
