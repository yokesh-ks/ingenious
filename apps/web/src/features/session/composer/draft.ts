const key = (sessionId: string) => `ingenious.draft.${sessionId}`;

/** What was typed in a session's composer and not sent, kept across reloads. */
export function loadDraft(sessionId: string): string {
  try {
    return localStorage.getItem(key(sessionId)) ?? "";
  } catch {
    return "";
  }
}

export function saveDraft(sessionId: string, text: string): void {
  try {
    if (text) localStorage.setItem(key(sessionId), text);
    else localStorage.removeItem(key(sessionId));
  } catch {
    // Storage can be off; the draft then lasts while the page is open.
  }
}
