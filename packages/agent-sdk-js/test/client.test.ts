// The client against a stand-in host on this machine.

import assert from "node:assert/strict";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { test } from "node:test";

import { answerApproval, connect, type AgentEventEnvelope, type ConnectionState } from "../src/index.js";

function frame(seq: number, event: object): string {
  const body = { v: "1.0", session_id: "s 1", seq, ts: 1, ...event };
  return `id: ${seq}\nevent: ${(event as { type: string }).type}\ndata: ${JSON.stringify(body)}\n\n`;
}

async function host(handle: (req: IncomingMessage, res: ServerResponse) => void) {
  const server = createServer(handle);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}`,
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections();
        server.close(() => resolve());
      }),
  };
}

test("it streams, reconnects and resumes after the last event", async () => {
  const asked: string[] = [];
  const server = await host((req, res) => {
    asked.push(`${req.url} ${req.headers.authorization}`);
    res.writeHead(200, { "content-type": "text/event-stream" });
    if (asked.length === 1) {
      res.write(": keep-alive\n\n");
      res.write(frame(1, { type: "run_started", turn: 1, message: "fix it" }));
      res.write(frame(2, { type: "text_delta", text: "Hel" }).slice(0, 20));
      setTimeout(() => res.end(frame(2, { type: "text_delta", text: "Hel" }).slice(20)), 10);
    } else {
      res.write(frame(2, { type: "text_delta", text: "Hel" }));
      res.write(frame(3, { type: "plan_updated" }));
      res.end(frame(4, { type: "run_finished", turn: 1, reason: { kind: "completed" } }));
    }
  });
  const events: AgentEventEnvelope[] = [];
  const states: ConnectionState["state"][] = [];
  const connection = connect({
    host: server.url,
    session: "s 1",
    token: "t0ken",
    retryMs: 5,
    onState: (s) => states.push(s.state),
    onEvent: (event) => {
      events.push(event);
      if (event.type === "run_finished") connection.close();
    },
  });
  await connection.done;
  await server.close();
  assert.deepEqual(
    events.map((e) => e.type),
    ["run_started", "text_delta", "run_finished"],
  );
  assert.equal(asked[0], "/api/sessions/s%201/agent-events?after=0 Bearer t0ken");
  assert.equal(asked[1], "/api/sessions/s%201/agent-events?after=2 Bearer t0ken");
  assert.equal(connection.last, 4);
  assert.deepEqual(states.slice(0, 4), ["connecting", "open", "retrying", "connecting"]);
  assert.equal(states.at(-1), "stopped");
});

test("a refusal stops it without retrying", async () => {
  let asked = 0;
  const server = await host((_req, res) => {
    asked += 1;
    res.writeHead(401, { "content-type": "application/json" });
    res.end(JSON.stringify({ code: "token_required", message: "no" }));
  });
  const states: ConnectionState[] = [];
  const connection = connect({
    host: server.url,
    session: "s1",
    onEvent: () => {},
    onState: (s) => states.push(s),
  });
  await connection.done;
  await server.close();
  assert.equal(asked, 1);
  assert.deepEqual(states.at(-1), { state: "stopped", reason: "token_required" });
});

test("an approval answer is posted with the token", async () => {
  const seen: string[] = [];
  const server = await host((req, res) => {
    let body = "";
    req.on("data", (chunk) => (body += chunk));
    req.on("end", () => {
      seen.push(`${req.method} ${req.url} ${req.headers.authorization} ${body}`);
      res.writeHead(req.url?.endsWith("/c1") ? 204 : 404);
      res.end();
    });
  });
  const answered = await answerApproval({
    host: `${server.url}/`,
    session: "s1",
    callId: "c1",
    decision: "approve",
    token: "t0ken",
  });
  const missing = await answerApproval({ host: server.url, session: "s1", callId: "c2", decision: "deny" });
  await server.close();
  assert.equal(answered, true);
  assert.equal(missing, false);
  assert.equal(
    seen[0],
    'POST /api/sessions/s1/agent-events/approvals/c1 Bearer t0ken {"decision":"approve"}',
  );
});
