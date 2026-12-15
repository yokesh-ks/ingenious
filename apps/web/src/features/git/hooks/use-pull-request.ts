import { useCallback, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { SessionPullRequest } from "@/api/types";

/** Tells every mounted `usePullRequest` of a session to read it again. */
const PULL_REQUEST_CHANGED = "ingenious:pull-request-changed";

export function notifyPullRequestChanged(sessionId: string) {
  window.dispatchEvent(new CustomEvent(PULL_REQUEST_CHANGED, { detail: sessionId }));
}

/** How often an open page asks GitHub where the pull request stands. */
export const PULL_REQUEST_REFRESH_MS = 60_000;

interface Options {
  refreshMs?: number;
}

/**
 * The pull request opened from a session and where it stands on GitHub
 * (PRD §6.2 Pull requests), read again while the page is open, when the tab
 * comes back into view and when the session opens one. `null` while none
 * was opened, or for a chat (`sessionId` `null`).
 */
export function usePullRequest(
  sessionId: string | null,
  { refreshMs = PULL_REQUEST_REFRESH_MS }: Options = {},
) {
  const [pullRequest, setPullRequest] = useState<SessionPullRequest | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(() => {
    if (sessionId === null) return;
    api.sessionPullRequest(sessionId).then(
      (found) => {
        setPullRequest(found);
        setError(null);
      },
      // The last state read stays shown beside the reason it is not fresh.
      (err: Error) => setError(err.message),
    );
  }, [sessionId]);

  useEffect(() => {
    setPullRequest(null);
    setError(null);
    if (sessionId === null) return;
    reload();
    const timer = window.setInterval(reload, refreshMs);
    const onVisible = () => {
      if (document.visibilityState === "visible") reload();
    };
    const onChanged = (event: Event) => {
      if ((event as CustomEvent<string>).detail === sessionId) reload();
    };
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener(PULL_REQUEST_CHANGED, onChanged);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener(PULL_REQUEST_CHANGED, onChanged);
    };
  }, [sessionId, reload, refreshMs]);

  return { pullRequest, error, reload };
}
