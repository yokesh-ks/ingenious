import type { SessionState } from "@/features/session/session-reducer";

/**
 * Tools that leave nothing behind outside the conversation, as the server
 * counts them; a call to any other tool means the agent acted on the
 * message. Older sessions' read-only names are included.
 */
const WITHOUT_EFFECT = new Set([
  "read",
  "read_file",
  "list_directory",
  "glob",
  "grep",
  "web_fetch",
  "todo_write",
  "ask_user_question",
  "present_files",
  "preview_open",
]);

/** The message `/undo` and the Undo action would take back, and why they
 * cannot when they cannot. */
export interface UndoTarget {
  /** The id of the last typed message; `null` when none is loaded. */
  messageId: string | null;
  /** Why it cannot be undone; `null` when it can. */
  reason: string | null;
}

/**
 * The last message the user typed and whether it can be undone (PRD §6.1
 * Sessions and resume): not while a turn runs, not once a compaction
 * summarised it, and not when the agent acted on it by calling a tool
 * that can change files or run commands. The server checks the same.
 */
export function undoTarget(state: Pick<SessionState, "messages" | "running">): UndoTarget {
  const items = state.messages;
  let index = items.length - 1;
  while (index >= 0) {
    const item = items[index];
    if (item.role === "user" && !item.steering) break;
    index--;
  }
  if (index === -1) return { messageId: null, reason: "There is no message to undo" };
  const messageId = items[index].id;
  if (state.running) return { messageId, reason: "Not while a turn is running" };
  const after = items.slice(index + 1);
  if (after.some((item) => item.role === "context" && item.kind === "compaction")) {
    return { messageId, reason: "The session was compacted after this message" };
  }
  if (after.some((item) => item.role === "tool" && !WITHOUT_EFFECT.has(item.name))) {
    return {
      messageId,
      reason: "The agent already acted on this message: it changed files or ran commands",
    };
  }
  return { messageId, reason: null };
}
