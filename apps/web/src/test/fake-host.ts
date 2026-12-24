import { HostClient } from "@/host/client";

type Handler = (request: { method: string; body: unknown; url: URL }) => unknown | Response;

/**
 * A host for tests: routes are "METHOD /path" keys; a handler returns a JSON
 * body or a Response. The handshake answers by default.
 */
export function fakeHost(routes: Record<string, Handler> = {}) {
  const calls: Array<{ method: string; path: string; body: unknown; auth: string | null }> = [];
  const table: Record<string, Handler> = {
    "POST /api/protocol/handshake": () => ({
      host: { version: 1, min_version: 1, capabilities: ["events", "inbox", "interface"] },
      granted: [],
      device_id: null,
    }),
    ...routes,
  };
  const fetchImpl: typeof fetch = async (input, init) => {
    const url = new URL(String(input), "http://host.test");
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : init?.body;
    const auth = new Headers(init?.headers).get("Authorization");
    calls.push({ method, path: url.pathname, body, auth });
    const handler = table[`${method} ${url.pathname}`];
    if (!handler) {
      return new Response(JSON.stringify({ error: "not found", code: "not_found" }), {
        status: 404,
      });
    }
    const result = handler({ method, body, url });
    if (result instanceof Response) return result;
    return new Response(result === undefined ? null : JSON.stringify(result), {
      status: result === undefined ? 204 : 200,
      headers: { "Content-Type": "application/json" },
    });
  };
  const client = (token: string | null = null) =>
    new HostClient({ base: "http://host.test", token, fetch: fetchImpl });
  return { client, calls, fetch: fetchImpl };
}

export function jsonError(status: number, error: string, code?: string): Response {
  return new Response(JSON.stringify({ error, code }), { status });
}
