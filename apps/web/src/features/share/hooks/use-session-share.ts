import { useCallback, useEffect, useState } from "react";
import type { SessionShare } from "@/api/types";
import { shareApi } from "../api/share-api";

/** A session's read-only link, with actions to make and revoke it. */
export function useSessionShare(sessionId: string) {
  const [share, setShare] = useState<SessionShare | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setShare(null);
    shareApi.sessionShare(sessionId).then(
      (found) => !cancelled && setShare(found),
      () => !cancelled && setShare(null),
    );
    return () => {
      cancelled = true;
    };
  }, [sessionId]);

  const create = useCallback(async () => {
    setBusy(true);
    try {
      const made = await shareApi.shareSession(sessionId);
      setShare(made);
      return made;
    } finally {
      setBusy(false);
    }
  }, [sessionId]);

  const revoke = useCallback(async () => {
    setBusy(true);
    try {
      await shareApi.revokeShare(sessionId);
      setShare(null);
    } finally {
      setBusy(false);
    }
  }, [sessionId]);

  return { share, busy, create, revoke };
}
