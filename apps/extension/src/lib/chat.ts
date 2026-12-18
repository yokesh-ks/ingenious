// Chatting with the host from the side panel (#581): a chat is a host
// session made with POST /api/chats, so it shows in the host's chat
// history. Messages go to the agent event API and the reply streams back
// on its event stream (docs/protocol/agent-events.md).

import type { Fetch, Pairing } from "./pairing.js";
import { SseParser } from "./sse.js";
import { t } from "./i18n.js";

/** The part of an agent event the panel reads. */
export interface AgentEvent {
  seq: number;
  type: string;
  [field: string]: unknown;
}

export type Failure = { ok: false; status?: number; error: string };

function auth(pairing: Pairing): Record<string, string> {
  return { authorization: `Bearer ${pairing.token}` };
}

async function refusal(response: Response): Promise<Failure> {
  const status = response.status;
  if (status === 401 || status === 403) {
    return { ok: false, status, error: t("extension.chat.chatOff") };
  }
  if (status === 404) return { ok: false, status, error: t("extension.chat.gone") };
  // The host says why in its error body, such as no model being set up.
  try {
    const body = (await response.json()) as { error?: unknown };
    if (typeof body.error === "string" && body.error !== "") {
      return { ok: false, status, error: t("extension.chat.refused", { reason: body.error }) };
    }
  } catch {
    // No error body.
  }
  return { ok: false, status, error: t("extension.chat.answered", { status }) };
}

export async function createChat(fetcher: Fetch, pairing: Pairing): Promise<{ ok: true; id: string } | Failure> {
  try {
    const response = await fetcher(`${pairing.host}/api/chats`, {
      method: "POST",
      headers: { ...auth(pairing), "content-type": "application/json" },
      body: "{}",
    });
    if (!response.ok) return refusal(response);
    const session = (await response.json()) as { id?: unknown };
    if (typeof session.id !== "string") return { ok: false, error: t("extension.chat.noSession") };
    return { ok: true, id: session.id };
  } catch {
    return { ok: false, error: t("extension.host.unreachable", { host: pairing.host }) };
  }
}

export async function sendMessage(
  fetcher: Fetch,
  pairing: Pairing,
  session: string,
  text: string,
  images: readonly { name: string; media_type: string; data: string }[] = [],
): Promise<{ ok: true } | Failure> {
  try {
    const response = await fetcher(
      `${pairing.host}/api/sessions/${encodeURIComponent(session)}/agent-events/messages`,
      {
        method: "POST",
        headers: { ...auth(pairing), "content-type": "application/json" },
        body: JSON.stringify(images.length > 0 ? { text, images } : { text }),
      },
    );
    if (!response.ok) return refusal(response);
    return { ok: true };
  } catch {
    return { ok: false, error: t("extension.host.unreachable", { host: pairing.host }) };
  }
}

export type Decision = "approve" | "deny";

/** Answers the approval a run waits on (docs/protocol/agent-events.md). */
export async function answerApproval(
  fetcher: Fetch,
  pairing: Pairing,
  session: string,
  callId: string,
  decision: Decision,
): Promise<{ ok: true } | Failure> {
  try {
    const response = await fetcher(
      `${pairing.host}/api/sessions/${encodeURIComponent(session)}/agent-events/approvals/${encodeURIComponent(callId)}`,
      {
        method: "POST",
        headers: { ...auth(pairing), "content-type": "application/json" },
        body: JSON.stringify({ decision }),
      },
    );
    // Nothing waits on it any more: it was answered on the host.
    if (response.ok || response.status === 404) return { ok: true };
    return refusal(response);
  } catch {
    return { ok: false, error: t("extension.host.unreachable", { host: pairing.host }) };
  }
}

export type StreamEnd = { kind: "closed" } | { kind: "refused"; status: number } | { kind: "dropped" };

/**
 * Reads a session's events after `after` until the stream ends or
 * `signal` aborts. Each event reaches `onEvent` once, in order.
 */
export async function follow(
  fetcher: Fetch,
  pairing: Pairing,
  session: string,
  after: number,
  onEvent: (event: AgentEvent) => void,
  signal: AbortSignal,
): Promise<StreamEnd> {
  let response: Response;
  try {
    response = await fetcher(
      `${pairing.host}/api/sessions/${encodeURIComponent(session)}/agent-events?after=${after}`,
      { headers: { ...auth(pairing), accept: "text/event-stream" }, signal },
    );
  } catch {
    return signal.aborted ? { kind: "closed" } : { kind: "dropped" };
  }
  if (!response.ok) {
    if (response.status === 401 || response.status === 403 || response.status === 404) {
      return { kind: "refused", status: response.status };
    }
    return { kind: "dropped" };
  }
  if (!response.body) return { kind: "dropped" };
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  const parser = new SseParser();
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      for (const raw of parser.push(decoder.decode(value, { stream: true }))) {
        const event = parseEvent(raw.data);
        if (event) onEvent(event);
      }
    }
  } catch {
    return signal.aborted ? { kind: "closed" } : { kind: "dropped" };
  }
  return signal.aborted ? { kind: "closed" } : { kind: "dropped" };
}

export function parseEvent(data: string): AgentEvent | undefined {
  try {
    const value = JSON.parse(data) as Record<string, unknown>;
    if (typeof value.seq !== "number" || typeof value.type !== "string") return undefined;
    return value as AgentEvent;
  } catch {
    return undefined;
  }
}

/** How long to wait before reconnecting after `attempt` drops in a row. */
export function backoff(attempt: number): number {
  return Math.min(30_000, 500 * 2 ** Math.max(0, attempt));
}
