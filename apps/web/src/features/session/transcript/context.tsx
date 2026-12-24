import { createContext, useContext } from "react";

/** What every transcript row may need: which session it is, and whether the viewer may act on it. */
export type TranscriptInfo = {
  sessionId: string;
  /** A shared page's viewer only watches. */
  readOnly: boolean;
  /** A project session can also branch into a new session from a message. */
  project: boolean;
  /** The log number of each message typed to start a turn, by item id. */
  userSeqs: Record<string, number>;
  /** Opens a session the transcript started, such as a branch. */
  open: (session: { id: string; project_id: string | null }) => void;
};

export const TranscriptContext = createContext<TranscriptInfo | null>(null);

export function useTranscript(): TranscriptInfo | null {
  return useContext(TranscriptContext);
}
