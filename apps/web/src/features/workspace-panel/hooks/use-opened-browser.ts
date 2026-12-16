import { useEffect, useRef } from "react";
import type { SessionEnvelope } from "@/api/types";
import { isBrowserTool } from "../model/browser";

/**
 * Opens the Browser tab when the agent first uses its browser (PRD §6.2
 * Workspace panel): the first browser tool call that arrives once the
 * session's history has loaded. Later calls leave the panel as the user
 * set it, so a closed Browser tab stays closed.
 */
export function useOpenedBrowser(
  sessionId: string,
  events: SessionEnvelope[],
  loaded: boolean,
  open: () => void,
) {
  // The newest sequence number already seen; null until the history loads.
  const seen = useRef<{ session: string; seq: number; opened: boolean } | null>(null);
  const openRef = useRef(open);
  openRef.current = open;

  useEffect(() => {
    if (!loaded) {
      seen.current = null;
      return;
    }
    const newest = events.reduce((max, e) => Math.max(max, e.seq), 0);
    const last = seen.current;
    if (last === null || last.session !== sessionId) {
      seen.current = { session: sessionId, seq: newest, opened: false };
      return;
    }
    const called = events.some(
      (e) => e.seq > last.seq && e.type === "tool_call" && isBrowserTool(e.name),
    );
    seen.current = { ...last, seq: Math.max(newest, last.seq), opened: last.opened || called };
    if (called && !last.opened) openRef.current();
  }, [sessionId, events, loaded]);
}
