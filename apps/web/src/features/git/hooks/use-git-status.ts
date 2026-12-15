import { useCallback, useEffect, useState } from "react";
import { api, type FolderSource } from "@/api/client";
import type { GitStatus } from "@/api/types";
import { sessionSocketUrl } from "@/features/session/hooks/use-session";

interface Options {
  createSocket?: (url: string) => WebSocket;
}

const defaultCreateSocket = (url: string) => new WebSocket(url);

/** Events after which files on disk may have changed. */
const REFRESH_ON = new Set([
  "file_changed",
  "changes_reverted",
  "tool_result",
  "turn_ended",
  "done",
  "error",
  "interrupted",
]);

/**
 * The branch and change counts of a project's folder, or of a session's own
 * folder (`{ session }`, as for a session in its own worktree), kept current
 * as the agent works. A chat (`null`) has no project, so no status is read.
 */
export function useGitStatus(
  folder: FolderSource | null,
  { createSocket = defaultCreateSocket }: Options = {},
) {
  const [status, setStatus] = useState<GitStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  // A stable key, so a new `{ session }` object for the same session does
  // not reload.
  const key = folder === null ? null : typeof folder === "string" ? folder : `s:${folder.session}`;

  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` names the folder
  const reload = useCallback(() => {
    if (folder === null) return;
    api.gitStatus(folder).then(
      (found) => {
        setStatus(found);
        setError(null);
      },
      (err: Error) => {
        setStatus(null);
        setError(err.message);
      },
    );
  }, [key]);

  useEffect(() => {
    if (key === null) return;
    reload();
    const socket = createSocket(sessionSocketUrl(window.location));
    socket.onmessage = (message: MessageEvent<string>) => {
      try {
        const event = JSON.parse(message.data) as { type?: unknown };
        if (typeof event.type === "string" && REFRESH_ON.has(event.type)) reload();
      } catch {
        // Not an event.
      }
    };
    return () => socket.close();
  }, [key, reload, createSocket]);

  return { status, error, reload };
}
