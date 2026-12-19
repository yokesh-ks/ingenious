// Follows a session's agent run on an Ingenious host and answers its
// approvals, over the agent event protocol
// (docs/protocol/agent-events.md). Works wherever `fetch` streams a
// response body: browsers, Node 22 and later, Deno and Bun.

import type { AgentEventEnvelope, ApprovalDecision } from "./events.js";
import { isKnown, parseEvent, ProtocolError } from "./parse.js";
import { SseParser } from "./sse.js";

/** Where the stream stands. */
export type ConnectionState =
  | { state: "connecting" }
  | { state: "open" }
  | { state: "retrying"; attempt: number; delayMs: number; reason: string }
  | { state: "stopped"; reason: string };

export interface HostOptions {
  /** The host's address, like `http://127.0.0.1:3001`. */
  host: string;
  /** The session to follow. */
  session: string;
  /**
   * A paired device's token that may chat. A page the host doesn't serve
   * needs one even on the same machine; it is sent as a bearer token,
   * never in the URL.
   */
  token?: string;
  /** The `fetch` to use; the global one by default. */
  fetch?: typeof fetch;
}

export interface ConnectOptions extends HostOptions {
  /** Called with each event, in order, once. */
  onEvent: (event: AgentEventEnvelope) => void;
  /** Called when the connection changes. */
  onState?: (state: ConnectionState) => void;
  /** Resume after this sequence number; 0 replays the whole session. */
  after?: number;
  /** The first wait before reconnecting; it doubles up to `maxRetryMs`. */
  retryMs?: number;
  maxRetryMs?: number;
  /** Reconnect when nothing, keep-alives included, came for this long.
   * The host sends a keep-alive every 15 seconds. */
  idleMs?: number;
  /** Stops the stream when aborted. */
  signal?: AbortSignal;
}

export interface Connection {
  /** Stops the stream. */
  close(): void;
  /** Settles when the stream stops for good. */
  done: Promise<void>;
  /** The last sequence number seen, to resume from later. */
  readonly last: number;
}

const encode = (text: string) => encodeURIComponent(text);

function base(host: string): string {
  return host.replace(/\/+$/, "");
}

/** The stream's address, resuming after `after`. */
export function eventsUrl(host: string, session: string, after = 0): string {
  return `${base(host)}/api/sessions/${encode(session)}/agent-events?after=${after}`;
}

/** Where to answer the approval for `callId`. */
export function approvalUrl(host: string, session: string, callId: string): string {
  return `${base(host)}/api/sessions/${encode(session)}/agent-events/approvals/${encode(callId)}`;
}

function headers(token: string | undefined, extra: Record<string, string>): Record<string, string> {
  return token ? { ...extra, authorization: `Bearer ${token}` } : extra;
}

/** A failure the stream won't recover from by reconnecting. */
class Final extends Error {}

async function reason(response: Response): Promise<string> {
  try {
    const body = (await response.json()) as { code?: string; message?: string };
    return body.code ?? body.message ?? `HTTP ${response.status}`;
  } catch {
    return `HTTP ${response.status}`;
  }
}

const sleep = (ms: number, signal: AbortSignal) =>
  new Promise<void>((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal.addEventListener("abort", () => {
      clearTimeout(timer);
      resolve();
    });
  });

/**
 * Follows a session's run: replays its events, then streams new ones,
 * reconnecting after a dropped connection and resuming where it left off.
 * It stops for good when the host refuses (401, 403, 404) or speaks a
 * major version this SDK can't read.
 */
export function connect(options: ConnectOptions): Connection {
  const doFetch = options.fetch ?? globalThis.fetch.bind(globalThis);
  const controller = new AbortController();
  options.signal?.addEventListener("abort", () => controller.abort());
  const first = options.retryMs ?? 500;
  const max = options.maxRetryMs ?? 30_000;
  const idleMs = options.idleMs ?? 45_000;
  let last = options.after ?? 0;
  let attempt = 0;
  const report = (state: ConnectionState) => options.onState?.(state);

  async function once(): Promise<void> {
    report({ state: "connecting" });
    const request = new AbortController();
    const stop = () => request.abort();
    controller.signal.addEventListener("abort", stop);
    let idle: ReturnType<typeof setTimeout> | undefined;
    const touch = () => {
      clearTimeout(idle);
      idle = setTimeout(() => request.abort(new Error("no data")), idleMs);
    };
    try {
      touch();
      const response = await doFetch(eventsUrl(options.host, options.session, last), {
        headers: headers(options.token, { accept: "text/event-stream" }),
        signal: request.signal,
      });
      if ([401, 403, 404].includes(response.status)) throw new Final(await reason(response));
      if (!response.ok || !response.body) throw new Error(`HTTP ${response.status}`);
      report({ state: "open" });
      const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
      const parser = new SseParser();
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        touch();
        for (const frame of parser.feed(value)) {
          let event;
          try {
            event = parseEvent(frame.data);
          } catch (error) {
            // A major version this SDK can't read stops it; one bad frame
            // isn't worth the connection.
            if (error instanceof ProtocolError && error.version) throw new Final(error.message);
            continue;
          }
          attempt = 0;
          if (!isKnown(event)) {
            if (typeof event.seq === "number") last = Math.max(last, event.seq);
            continue;
          }
          if (event.seq > last) {
            last = event.seq;
            options.onEvent(event);
          }
        }
      }
      throw new Error("the host closed the stream");
    } finally {
      clearTimeout(idle);
      controller.signal.removeEventListener("abort", stop);
    }
  }

  const done = (async () => {
    while (!controller.signal.aborted) {
      try {
        await once();
      } catch (error) {
        if (controller.signal.aborted) break;
        const why = error instanceof Error ? error.message : String(error);
        if (error instanceof Final) {
          report({ state: "stopped", reason: why });
          return;
        }
        const delayMs = Math.min(first * 2 ** Math.min(attempt, 16), max);
        attempt += 1;
        report({ state: "retrying", attempt, delayMs, reason: why });
        await sleep(delayMs, controller.signal);
      }
    }
    report({ state: "stopped", reason: "closed" });
  })();

  return {
    close: () => controller.abort(),
    done,
    get last() {
      return last;
    },
  };
}

export interface ApprovalOptions extends HostOptions {
  /** The `call_id` of the `approval_requested` event. */
  callId: string;
  decision: ApprovalDecision;
}

/**
 * Answers the approval the agent waits on. Resolves `true` when it was
 * waiting, `false` when nothing waits on that call; the answer then shows
 * on the stream as `approval_resolved`. Rejects on any other refusal.
 */
export async function answerApproval(options: ApprovalOptions): Promise<boolean> {
  const doFetch = options.fetch ?? globalThis.fetch.bind(globalThis);
  const response = await doFetch(approvalUrl(options.host, options.session, options.callId), {
    method: "POST",
    headers: headers(options.token, { "content-type": "application/json" }),
    body: JSON.stringify({ decision: options.decision }),
  });
  if (response.status === 204) return true;
  if (response.status === 404) return false;
  throw new Error(`the host refused the answer: ${await reason(response)}`);
}
