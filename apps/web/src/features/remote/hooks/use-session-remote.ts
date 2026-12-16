import { useCallback, useEffect, useState } from "react";
import type { RemoteSession } from "@/api/types";
import { remoteApi } from "../api/remote-api";

/** Where a session runs when it runs on another machine; `null` while
 * loading and for a session that runs here. */
export function useSessionRemote(sessionId: string) {
  const [remote, setRemote] = useState<RemoteSession | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    let cancelled = false;
    // The version only asks for a fresh read.
    void version;
    remoteApi.sessionRemote(sessionId).then(
      (found) => !cancelled && setRemote(found),
      () => !cancelled && setRemote(null),
    );
    return () => {
      cancelled = true;
    };
  }, [sessionId, version]);

  const reload = useCallback(() => setVersion((v) => v + 1), []);
  return { remote, reload };
}
