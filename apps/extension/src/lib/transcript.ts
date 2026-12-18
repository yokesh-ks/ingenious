// The chat the side panel shows, built from the host's agent events.

import type { AgentEvent } from "./chat.js";
// The transcript is `t` here, so the lookup goes by its other name.
import { t as translate } from "./i18n.js";

export interface Bubble {
  role: "user" | "assistant" | "note";
  text: string;
  /** A user message the host hasn't started a run for yet. */
  pending?: boolean;
}

export interface Transcript {
  bubbles: Bubble[];
  running: boolean;
  /** The last sequence number seen, to resume the stream after. */
  last: number;
  /** Text streamed for the current step, so a completed step isn't added twice. */
  streamed: boolean;
  /** The approval the run waits on, which the panel can answer (#583). */
  asking?: Asking;
}

export interface Asking {
  callId: string;
  command: string;
}

export const EMPTY: Transcript = { bubbles: [], running: false, last: 0, streamed: false };

function lastAssistant(bubbles: Bubble[]): Bubble[] {
  const last = bubbles.at(-1);
  return last?.role === "assistant" ? bubbles : [...bubbles, { role: "assistant", text: "" }];
}

function appendToReply(bubbles: Bubble[], text: string, separator = ""): Bubble[] {
  const next = lastAssistant(bubbles);
  const last = next.at(-1)!;
  const joined = last.text === "" ? text : last.text + separator + text;
  return [...next.slice(0, -1), { ...last, text: joined }];
}

/** Shows a message the user just sent, until its run starts. */
export function sent(transcript: Transcript, text: string): Transcript {
  return { ...transcript, bubbles: [...transcript.bubbles, { role: "user", text, pending: true }] };
}

/** Takes back a sent message the host refused. */
export function unsent(transcript: Transcript, text: string): Transcript {
  const index = transcript.bubbles.findLastIndex((b) => b.pending && b.text === text);
  if (index < 0) return transcript;
  return { ...transcript, bubbles: transcript.bubbles.filter((_, i) => i !== index) };
}

export function apply(transcript: Transcript, event: AgentEvent): Transcript {
  if (event.seq <= transcript.last) return transcript;
  const t = { ...transcript, last: event.seq };
  switch (event.type) {
    case "run_started": {
      const message = typeof event.message === "string" ? event.message : undefined;
      let bubbles = t.bubbles;
      if (message !== undefined) {
        const pending = bubbles.findIndex((b) => b.pending && b.text === message);
        bubbles =
          pending >= 0
            ? bubbles.map((b, i) => (i === pending ? { role: "user", text: b.text } : b))
            : [...bubbles, { role: "user", text: message }];
      }
      return { ...t, bubbles, running: true, streamed: false };
    }
    case "text_delta":
      return typeof event.text === "string"
        ? { ...t, bubbles: appendToReply(t.bubbles, event.text), streamed: true }
        : t;
    case "message_completed": {
      // Replayed history has the whole step and no pieces.
      if (t.streamed || typeof event.text !== "string" || event.text === "") return { ...t, streamed: false };
      return { ...t, bubbles: appendToReply(t.bubbles, event.text, "\n\n"), streamed: false };
    }
    case "approval_requested":
      return {
        ...t,
        bubbles: [...t.bubbles, { role: "note", text: translate("extension.transcript.waiting") }],
        asking:
          typeof event.call_id === "string"
            ? { callId: event.call_id, command: typeof event.command === "string" ? event.command : "" }
            : t.asking,
      };
    case "approval_resolved":
      return t.asking?.callId === event.call_id ? { ...t, asking: undefined } : t;
    case "run_finished": {
      const why = event.reason as { kind?: string; message?: string } | undefined;
      const bubbles =
        why?.kind === "error"
          ? [...t.bubbles, { role: "note" as const, text: why.message ? translate("extension.transcript.runFailedBecause", { reason: why.message }) : translate("extension.transcript.runFailed") }]
          : why?.kind === "interrupted"
            ? [...t.bubbles, { role: "note" as const, text: translate("extension.transcript.stopped") }]
            : t.bubbles;
      return { ...t, bubbles, running: false, streamed: false, asking: undefined };
    }
    case "error":
      return {
        ...t,
        bubbles: [...t.bubbles, { role: "note", text: typeof event.message === "string" ? event.message : translate("extension.transcript.wentWrong") }],
        running: false,
        asking: undefined,
      };
    default:
      return t;
  }
}
