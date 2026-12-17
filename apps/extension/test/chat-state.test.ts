import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { CHAT_KEY, ChatState, type ChatDeps, type ChatView } from "../src/lib/chat-state.js";
import type { PageContext } from "../src/lib/page.js";
import type { Pairing } from "../src/lib/pairing.js";
import { fakeFetch, fakeStorage, type Answer, type Sent } from "./fake.js";

const pairing: Pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 1 };

function sse(...events: Record<string, unknown>[]): string {
  return events.map((e) => `id: ${e.seq}\nevent: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`).join("") + ": keep-alive\n\n";
}

function setup(answer: (sent: Sent) => Answer, page: PageContext | { error: string } = { title: "T", url: "https://e.com", text: "body" }) {
  const storage = fakeStorage();
  const host = fakeFetch(answer);
  const order: string[] = [];
  let state: ChatState;
  let sleeps = 0;
  const deps: ChatDeps = {
    storage,
    fetch: async (url, init) => {
      order.push(`fetch ${url}`);
      return host.fetch(url, init);
    },
    readPage: async () => {
      order.push("readPage");
      return page;
    },
    // The fake stream ends after its events; stop following on the first reconnect.
    sleep: async () => {
      sleeps += 1;
      state.close();
    },
  };
  const views: ChatView[] = [];
  state = new ChatState(deps, (view) => views.push(view));
  return { state, storage, host, order, views, sleeps: () => sleeps };
}

function chatHost(events: Record<string, unknown>[], refuse?: number) {
  return (sent: Sent): Answer => {
    if (sent.url.endsWith("/api/chats")) return { status: 201, body: { id: "s1" } };
    if (sent.url.endsWith("/agent-events/messages")) return refuse ? { status: refuse } : { status: 202 };
    if (sent.url.includes("/agent-events?after=")) return { status: 200, sse: sse(...events) };
    return { status: 500 };
  };
}

test("the first message makes a host chat, sends with the token and streams the reply", async () => {
  const { state, storage, host, views } = setup(
    chatHost([
      { seq: 1, type: "run_started", message: "hi" },
      { seq: 2, type: "text_delta", text: "Hello" },
      { seq: 3, type: "run_finished", reason: { kind: "completed" } },
    ]),
  );
  await state.open(pairing);
  assert.equal(await state.send("  hi ", false), true);
  const made = host.sent.find((s) => s.url.endsWith("/api/chats"))!;
  assert.equal(made.method, "POST");
  assert.equal(made.headers.authorization, "Bearer t1");
  assert.deepEqual(storage.items[CHAT_KEY], { host: pairing.host, session: "s1" });
  const message = host.sent.find((s) => s.url.endsWith("/agent-events/messages"))!;
  assert.equal(message.url, "http://127.0.0.1:3000/api/sessions/s1/agent-events/messages");
  assert.deepEqual(message.body, { text: "hi" });
  await state.following;
  const seen = views.map((v) => v.transcript.bubbles).find((b) => b.length === 2);
  assert.deepEqual(seen, [
    { role: "user", text: "hi" },
    { role: "assistant", text: "Hello" },
  ]);
});

test("the page is read first, inside the click, and travels with the message", async () => {
  const { state, host, order } = setup(chatHost([]));
  await state.open(pairing);
  assert.equal(await state.send("sum up", true), true);
  assert.equal(order[0], "readPage");
  const message = host.sent.find((s) => s.url.endsWith("/agent-events/messages"))!;
  assert.deepEqual(message.body, { text: "sum up\n\n---\nPage: T\nhttps://e.com\n\nbody" });
});

test("a page that can't be read stops the send and says why", async () => {
  const { state, host } = setup(chatHost([]), { error: "Can't read it." });
  await state.open(pairing);
  assert.equal(await state.send("sum up", true), false);
  assert.equal(state.view.error, "Can't read it.");
  assert.equal(host.sent.length, 0);
});

test("a host that won't let this browser chat says to turn Chat on, and takes the message back", async () => {
  const { state } = setup(chatHost([], 403));
  await state.open(pairing);
  assert.equal(await state.send("hi", false), false);
  assert.match(state.view.error ?? "", /Turn on Chat/);
  assert.equal(state.view.transcript.bubbles.some((b) => b.pending), false);
});

test("reopening the panel follows the last chat from where the stream left off", async () => {
  const { state, storage, host } = setup(chatHost([{ seq: 1, type: "run_started", message: "old" }]));
  storage.items[CHAT_KEY] = { host: pairing.host, session: "s9" };
  await state.open(pairing);
  await state.following;
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3000/api/sessions/s9/agent-events?after=0");
  assert.equal(host.sent[0]!.headers.authorization, "Bearer t1");
});

test("a chat paired with another host isn't reopened", async () => {
  const { state, storage, host } = setup(chatHost([]));
  storage.items[CHAT_KEY] = { host: "http://192.168.1.5:3000", session: "s9" };
  await state.open(pairing);
  assert.equal(host.sent.length, 0);
  assert.equal(state.session, undefined);
});

test("a chat the host no longer has is forgotten", async () => {
  const { state, storage } = setup((sent) => (sent.url.includes("agent-events?after=") ? { status: 404 } : { status: 500 }));
  storage.items[CHAT_KEY] = { host: pairing.host, session: "gone" };
  await state.open(pairing);
  await state.following;
  assert.equal(CHAT_KEY in storage.items, false);
  assert.equal(state.session, undefined);
});

test("a new chat starts fresh", async () => {
  const { state, storage } = setup(chatHost([]));
  await state.open(pairing);
  await state.send("hi", false);
  await state.newChat();
  assert.equal(CHAT_KEY in storage.items, false);
  assert.deepEqual(state.view.transcript.bubbles, []);
});

test("the host's own reason shows when it can't start a chat", async () => {
  const { state } = setup((sent) =>
    sent.url.endsWith("/api/chats") ? { status: 409, body: { error: "no model provider is configured" } } : { status: 500 },
  );
  await state.open(pairing);
  assert.equal(await state.send("hi", false), false);
  assert.equal(state.view.error, "Ingenious couldn't take the message: no model provider is configured");
});
