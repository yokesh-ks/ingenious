import { useEffect, useRef } from "react";
import type { SessionEnvelope } from "@/api/types";

/** Opens the Preview tab on a port, at a page inside the app. */
export type OpenPreview = (port: number, page?: string) => void;

/**
 * Opens the Preview tab each time the agent calls `preview_open` (PRD §6.2
 * Workspace panel). Only events that arrive once the session's history has
 * loaded count, so reopening a session does not reopen its old previews.
 */
export function useOpenedPreviews(
  sessionId: string,
  events: SessionEnvelope[],
  loaded: boolean,
  open: OpenPreview,
) {
  // The newest sequence number already seen; null until the history loads.
  const seen = useRef<{ session: string; seq: number } | null>(null);
  const openRef = useRef(open);
  openRef.current = open;

  useEffect(() => {
    if (!loaded) {
      seen.current = null;
      return;
    }
    const newest = events.reduce((max, e) => Math.max(max, e.seq), 0);
    const last = seen.current;
    seen.current = { session: sessionId, seq: Math.max(newest, last?.seq ?? 0) };
    if (last === null || last.session !== sessionId) return;
    for (const event of events) {
      if (event.seq > last.seq && event.type === "preview_opened") {
        openRef.current(event.port, event.path);
      }
    }
  }, [sessionId, events, loaded]);
}
