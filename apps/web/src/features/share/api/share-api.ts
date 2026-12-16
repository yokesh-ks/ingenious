import { post, request } from "@/api/client";
import type { SessionEnvelope, SessionShare, SharedSession } from "@/api/types";
import type { SessionSource } from "@/features/session/hooks/use-session";

const owned = (sessionId: string) => `/api/sessions/${encodeURIComponent(sessionId)}/share`;
const shared = (token: string) => `/api/shared/${encodeURIComponent(token)}`;

/** Read-only links to a session (PRD §6.2 Session sharing). */
export const shareApi = {
  /** The session's link; `null` when it has none. */
  sessionShare: (sessionId: string) => request<SessionShare | null>(owned(sessionId)),
  /** Makes the session's link, or returns the one it has. */
  shareSession: (sessionId: string) => post<SessionShare>(owned(sessionId), {}),
  /** Revokes the session's link: it stops working at once. */
  revokeShare: (sessionId: string) => request<void>(owned(sessionId), { method: "DELETE" }),
  /** What a link shows about its session. */
  sharedSession: (token: string) => request<SharedSession>(shared(token)),
};

/** The address a teammate opens to watch the session. */
export function shareUrl(origin: string, token: string): string {
  return `${origin}/shared/${encodeURIComponent(token)}`;
}

/** A link's events, read through its read-only routes; they are addressed
 * to the link's token, never the session's id. */
export function sharedSource(token: string): SessionSource {
  const events = (query: Record<string, string>) =>
    request<SessionEnvelope[]>(`${shared(token)}/events?${new URLSearchParams(query)}`);
  return {
    socketUrl: (location) => {
      const scheme = location.protocol === "https:" ? "wss" : "ws";
      return `${scheme}://${location.host}${shared(token)}/ws`;
    },
    events: (after) => events({ after: String(after) }),
    eventsPage: ({ before, limit }) =>
      events({
        ...(before === undefined ? {} : { before: String(before) }),
        limit: String(limit),
      }),
  };
}
