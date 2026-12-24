import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useHost } from "@/host";
import type { SessionEnvelope } from "@/protocol";
import type { LiveSession } from "../session/use-live-session";

/**
 * A session's whole log: fetched once from the start, then joined with the
 * events the live view has received since, so the Trajectory and Statistics
 * tabs see every turn, not just the page the transcript loaded.
 */
export function useFullLog(session: LiveSession): {
  events: SessionEnvelope[];
  loading: boolean;
  error: unknown;
} {
  const host = useHost();
  const query = useQuery({
    queryKey: ["session-log", session.sessionId],
    queryFn: () =>
      host.get<SessionEnvelope[]>(
        `/api/sessions/${encodeURIComponent(session.sessionId)}/events?after=0`,
      ),
    staleTime: Number.POSITIVE_INFINITY,
  });
  const live = session.events;
  const events = useMemo(() => {
    const fetched = query.data ?? [];
    const last = fetched.at(-1)?.seq ?? -1;
    return [...fetched, ...live.filter((e) => e.seq > last)];
  }, [query.data, live]);
  return { events, loading: query.isPending, error: query.error };
}
