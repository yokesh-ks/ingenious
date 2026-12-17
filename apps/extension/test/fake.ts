// A fake host and Chrome storage for the tests.

import type { Fetch } from "../src/lib/pairing.js";
import type { Storage } from "../src/lib/store.js";

export interface Sent {
  url: string;
  method: string;
  headers: Record<string, string>;
  body: unknown;
}

export type Answer = { status: number; body?: unknown; sse?: string } | "down";

export function fakeFetch(answer: (sent: Sent) => Answer): { fetch: Fetch; sent: Sent[] } {
  const sent: Sent[] = [];
  const fetch: Fetch = async (url, init) => {
    const request: Sent = {
      url,
      method: init.method ?? "GET",
      headers: (init.headers ?? {}) as Record<string, string>,
      body: typeof init.body === "string" ? JSON.parse(init.body) : undefined,
    };
    sent.push(request);
    const reply = answer(request);
    if (reply === "down") throw new TypeError("Failed to fetch");
    if (reply.sse !== undefined) {
      return new Response(reply.sse, { status: reply.status, headers: { "content-type": "text/event-stream" } });
    }
    return new Response(reply.body === undefined ? null : JSON.stringify(reply.body), { status: reply.status });
  };
  return { fetch, sent };
}

export function fakeStorage(): Storage & { items: Record<string, unknown> } {
  const items: Record<string, unknown> = {};
  return {
    items,
    get: async (key) => (key in items ? { [key]: items[key] } : {}),
    set: async (more) => {
      Object.assign(items, more);
    },
    remove: async (key) => {
      delete items[key];
    },
  };
}
