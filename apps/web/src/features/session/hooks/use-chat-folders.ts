import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ChatFolder } from "@/api/types";

/** Tells every mounted list of chat folders to refetch. */
const FOLDERS_CHANGED = "ingenious:chat-folders-changed";

export function notifyChatFoldersChanged() {
  window.dispatchEvent(new CustomEvent(FOLDERS_CHANGED));
}

/** The chat folders, by name (PRD §6.2 Chats); `null` while loading. */
export function useChatFolders() {
  const [folders, setFolders] = useState<ChatFolder[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    const load = () =>
      api.chatFolders().then(
        (list) => {
          if (!live) return;
          setFolders(list);
          setError(null);
        },
        (err: Error) => live && setError(err.message),
      );
    load();
    window.addEventListener(FOLDERS_CHANGED, load);
    return () => {
      live = false;
      window.removeEventListener(FOLDERS_CHANGED, load);
    };
  }, []);

  return { folders, error };
}
