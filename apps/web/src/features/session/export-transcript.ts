import { api } from "@/api/client";
import type { SessionTranscript } from "@/api/types";

/** The file name a transcript is saved under, from the session's title. */
export function transcriptFileName(transcript: SessionTranscript): string {
  const slug = transcript.title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
  return `${slug || "session"}-transcript.json`;
}

/** Downloads a session's transcript (its messages, tool calls and their
 * results, in order) as a JSON file. A running session exports what it
 * has logged so far. */
export async function exportTranscript(sessionId: string): Promise<void> {
  const transcript = await api.sessionTranscript(sessionId);
  const blob = new Blob([`${JSON.stringify(transcript, null, 2)}\n`], {
    type: "application/json",
  });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = transcriptFileName(transcript);
  document.body.append(link);
  link.click();
  link.remove();
  // Revoked after the click has handed the file to the browser.
  setTimeout(() => URL.revokeObjectURL(url), 0);
}
