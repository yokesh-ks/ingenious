import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  ACTIONS_KEY,
  BRIDGE_NAME,
  Bridge,
  TOOLS,
  actionsOn,
  bridgeUrl,
  describeCall,
  openable,
  run,
  setActions,
  type BridgeState,
  type Outcome,
  type Socket,
  type Tab,
  type Target,
} from "../src/lib/actions.js";
import { answerApproval } from "../src/lib/chat.js";
import { ChatState } from "../src/lib/chat-state.js";
import type { Pairing } from "../src/lib/pairing.js";
import { fakeFetch, fakeStorage } from "./fake.js";

const pairing: Pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 1 };

function fakeTab() {
  const done: string[] = [];
  const tab: Tab = {
    read: async () => ({ title: "Docs", url: "https://e.com/docs", text: "Hello\n\n\n\nworld" }),
    open: async (url) => {
      done.push(`open ${url}`);
      return { output: `Opened ${url}` };
    },
    click: async (target: Target) => {
      done.push(`click ${target.selector ?? target.text}`);
      return { output: "Clicked" };
    },
    type: async (target: Target, value: string, enter: boolean) => {
      done.push(`type ${value} into ${target.selector ?? target.text ?? "focus"}${enter ? " enter" : ""}`);
      return { output: "Typed" };
    },
  };
  return { tab, done };
}

test("only reading the tab goes without asking; acting asks every time", () => {
  const ask = Object.fromEntries(TOOLS.map((tool) => [tool.name, tool.always_ask]));
  assert.deepEqual(ask, { read_tab: false, navigate: true, click: true, type: true });
});

test("each tool does what it says in the tab and refuses what it can't", async () => {
  const { tab, done } = fakeTab();
  const read = await run(tab, "read_tab", {});
  assert.equal(read.output, "Docs\nhttps://e.com/docs\n\nHello\n\nworld");
  assert.equal((await run(tab, "navigate", { url: "https://example.com/" })).output, "Opened https://example.com/");
  for (const url of ["javascript:alert(1)", "file:///etc/passwd", "chrome://settings", 7]) {
    const refused = await run(tab, "navigate", { url });
    assert.equal(refused.is_error, true, `${url} was opened`);
  }
  await run(tab, "click", { text: "Sign up" });
  assert.equal((await run(tab, "click", {})).is_error, true);
  await run(tab, "type", { selector: "#q", value: "milk", enter: true });
  assert.equal((await run(tab, "type", { selector: "#q" })).is_error, true);
  assert.equal((await run(tab, "delete_everything", {})).is_error, true);
  assert.deepEqual(done, ["open https://example.com/", "click Sign up", "type milk into #q enter"]);
});

test("a tab that can't be read says why", async () => {
  const { tab } = fakeTab();
  tab.read = async () => ({ error: "Chrome's own pages can't be read." });
  const outcome = await run(tab, "read_tab", {});
  assert.deepEqual(outcome, { output: "Chrome's own pages can't be read.", is_error: true });
});

test("only http and https addresses are openable", () => {
  assert.equal(openable("https://a.b/c"), true);
  assert.equal(openable("http://localhost:3000"), true);
  assert.equal(openable("ftp://a.b"), false);
  assert.equal(openable("not a url"), false);
});

test("the bridge address carries the device's token on the host's own scheme", () => {
  assert.equal(bridgeUrl(pairing), "ws://127.0.0.1:3000/api/browser-bridge?access_token=t1");
  assert.equal(
    bridgeUrl({ ...pairing, host: "https://box.example" }),
    "wss://box.example/api/browser-bridge?access_token=t1",
  );
});

test("a browser call is named for the approval", () => {
  assert.deepEqual(describeCall('rpc__browser__navigate {"url":"https://e.com"}'), {
    tool: "navigate",
    url: "https://e.com",
    target: "",
    value: "",
  });
  assert.deepEqual(describeCall('rpc__browser__type {"selector":"#q","value":"milk"}'), {
    tool: "type",
    url: "",
    target: "#q",
    value: "milk",
  });
  assert.equal(describeCall("bash ls"), undefined);
});

test("the choice to allow browser actions is off until turned on", async () => {
  const storage = fakeStorage();
  assert.equal(await actionsOn(storage), false);
  await setActions(storage, true);
  assert.equal(storage.items[ACTIONS_KEY], true);
  assert.equal(await actionsOn(storage), true);
});

class FakeSocket implements Socket {
  sent: Record<string, unknown>[] = [];
  closed = false;
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  constructor(readonly url: string) {}
  send(text: string): void {
    this.sent.push(JSON.parse(text));
  }
  close(): void {
    this.closed = true;
  }
  receive(message: Record<string, unknown>): void {
    this.onmessage?.({ data: JSON.stringify(message) });
  }
}

function bridgeSetup() {
  const sockets: FakeSocket[] = [];
  const states: BridgeState[] = [];
  const { tab, done } = fakeTab();
  let wake: () => void = () => {};
  const bridge = new Bridge(
    {
      connect: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
      tab,
      sleep: () => new Promise((resolve) => (wake = resolve)),
    },
    (state) => states.push(state),
  );
  return { bridge, sockets, states, done, wake: () => wake() };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

test("the bridge registers the browser's tools and answers the host's calls", async () => {
  const { bridge, sockets, states, done } = bridgeSetup();
  bridge.start(pairing);
  const socket = sockets[0]!;
  assert.equal(socket.url, "ws://127.0.0.1:3000/api/browser-bridge?access_token=t1");
  socket.onopen?.();
  const register = socket.sent[0]!;
  assert.equal(register.method, "register");
  const params = register.params as { name: string; tools: { name: string }[] };
  assert.equal(params.name, BRIDGE_NAME);
  assert.deepEqual(params.tools.map((tool) => tool.name), ["read_tab", "navigate", "click", "type"]);
  socket.receive({ jsonrpc: "2.0", id: 1, result: { toolset: "rpc:browser", tools: [] } });
  assert.equal(bridge.state, "on");

  socket.receive({ jsonrpc: "2.0", id: 7, method: "call", params: { tool: "click", arguments: { text: "Next" } } });
  await tick();
  assert.deepEqual(done, ["click Next"]);
  assert.deepEqual(socket.sent[1], { jsonrpc: "2.0", id: 7, result: { output: "Clicked" } as Outcome });

  bridge.stop();
  assert.equal(socket.closed, true);
  assert.deepEqual(states, ["connecting", "on", "off"]);
});

test("a dropped bridge connects again, and a refused one stops", async () => {
  const { bridge, sockets, wake } = bridgeSetup();
  bridge.start(pairing);
  sockets[0]!.onopen?.();
  sockets[0]!.receive({ jsonrpc: "2.0", id: 1, result: {} });
  sockets[0]!.onclose?.();
  assert.equal(bridge.state, "connecting");
  wake();
  await bridge.stopped;
  assert.equal(sockets.length, 2, "it connected again");

  sockets[1]!.onopen?.();
  sockets[1]!.receive({ jsonrpc: "2.0", id: 1, error: { code: -32602, message: "no" } });
  assert.equal(bridge.state, "refused");
  assert.equal(sockets[1]!.closed, true);
});

test("a host that never lets the bridge in is reported as refusing it", async () => {
  const { bridge, sockets, wake } = bridgeSetup();
  bridge.start(pairing);
  for (let i = 0; i < 3; i++) {
    sockets[i]!.onclose?.();
    if (bridge.state === "refused") break;
    wake();
    await bridge.stopped;
  }
  assert.equal(bridge.state, "refused");
  assert.equal(sockets.length, 3);
});

test("an approval is answered on the host with the device's token", async () => {
  const host = fakeFetch(() => ({ status: 204 }));
  const done = await answerApproval(host.fetch, pairing, "s 1", "c/1", "deny");
  assert.deepEqual(done, { ok: true });
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3000/api/sessions/s%201/agent-events/approvals/c%2F1");
  assert.equal(host.sent[0]!.headers.authorization, "Bearer t1");
  assert.deepEqual(host.sent[0]!.body, { decision: "deny" });
  // Answered elsewhere already: nothing is left to answer.
  assert.deepEqual(await answerApproval(fakeFetch(() => ({ status: 404 })).fetch, pairing, "s", "c", "approve"), { ok: true });
  const refused = await answerApproval(fakeFetch(() => ({ status: 403 })).fetch, pairing, "s", "c", "approve");
  assert.equal(refused.ok, false);
});

test("the panel answers the approval its chat waits on", async () => {
  const events = [
    { seq: 1, type: "run_started", message: "go" },
    { seq: 2, type: "approval_requested", call_id: "c1", kind: "command", command: "rpc__browser__click {}" },
  ];
  const host = fakeFetch((sent) => {
    if (sent.url.endsWith("/api/chats")) return { status: 201, body: { id: "s1" } };
    if (sent.url.endsWith("/agent-events/messages")) return { status: 202 };
    if (sent.url.includes("/agent-events?after=")) {
      const body = events.map((e) => `id: ${e.seq}\ndata: ${JSON.stringify(e)}\n\n`).join("");
      return { status: 200, sse: body };
    }
    if (sent.url.includes("/approvals/")) return { status: 204 };
    return { status: 500 };
  });
  const chat = new ChatState(
    { storage: fakeStorage(), fetch: host.fetch, readPage: async () => ({ error: "x" }), sleep: () => new Promise(() => {}) },
    () => {},
  );
  await chat.open(pairing);
  await chat.send("go", false);
  for (let i = 0; i < 50 && !chat.view.transcript.asking; i++) await tick();
  assert.equal(chat.view.transcript.asking?.callId, "c1");
  assert.equal(await chat.answer("approve"), true);
  assert.equal(chat.view.transcript.asking, undefined);
  const answer = host.sent.find((sent) => sent.url.includes("/approvals/"))!;
  assert.deepEqual(answer.body, { decision: "approve" });
  chat.close();
});
