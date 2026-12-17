// The side panel page: draws the pairing state and the chat, and wires
// their buttons.

import { ChatState, type ChatView } from "../lib/chat-state.js";
import { PanelState, type View } from "../lib/controller.js";
import { readPage, readable, splitPage, type PageContext } from "../lib/page.js";
import { PAIRING_KEY } from "../lib/store.js";
import { statusText } from "../lib/status.js";

const CHECK_EVERY_MS = 60_000;

function element<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`the side panel has no #${id}`);
  return found as T;
}

const title = element("status-title");
const detail = element("status-detail");
const retry = element<HTMLButtonElement>("retry");
const unpair = element<HTMLButtonElement>("unpair");
const form = element<HTMLFormElement>("pair");
const input = element<HTMLInputElement>("pair-input");
const submit = element<HTMLButtonElement>("pair-button");
const error = element("pair-error");
const chatSection = element("chat");
const messages = element<HTMLOListElement>("messages");
const chatError = element("chat-error");
const composer = element<HTMLFormElement>("composer");
const message = element<HTMLTextAreaElement>("message");
const attach = element<HTMLInputElement>("attach");
const send = element<HTMLButtonElement>("send");
const newChat = element<HTMLButtonElement>("new-chat");

async function readCurrentPage(): Promise<PageContext | { error: string }> {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (tab?.id === undefined) return { error: "There's no page to attach." };
  if (!readable(tab.url)) return { error: "Chrome doesn't let extensions read this page." };
  try {
    const [injected] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: readPage });
    if (injected?.result) return injected.result;
  } catch {
    // No access to this tab yet.
  }
  return {
    error: "Ingenious can't read this page yet. Click the Ingenious button in the toolbar while on the page, then send again.",
  };
}

function bubble(role: string, text: string, extra?: string): HTMLLIElement {
  const item = document.createElement("li");
  item.className = role;
  if (extra) item.classList.add(extra);
  item.textContent = text;
  return item;
}

function renderChat(view: ChatView): void {
  const atBottom = messages.scrollHeight - messages.scrollTop - messages.clientHeight < 40;
  const items: HTMLLIElement[] = view.transcript.bubbles.map((b) => {
    if (b.role !== "user") return bubble(b.role, b.text);
    const { text, page } = splitPage(b.text);
    const item = bubble("user", text, b.pending ? "pending" : undefined);
    if (page) {
      const note = document.createElement("span");
      note.className = "page";
      note.textContent = `Page attached: ${page}`;
      item.append(note);
    }
    return item;
  });
  if (view.transcript.running) items.push(bubble("working", "Working…"));
  messages.replaceChildren(...items);
  if (atBottom) chatSection.scrollIntoView({ block: "end" });
  chatError.hidden = !view.error;
  chatError.textContent = view.error ?? "";
  send.disabled = view.busy;
  newChat.disabled = view.busy || view.transcript.bubbles.length === 0;
}

const chat = new ChatState(
  {
    storage: chrome.storage.local,
    fetch: (url, init) => fetch(url, init),
    readPage: readCurrentPage,
    sleep: (ms) => new Promise((done) => setTimeout(done, ms)),
  },
  renderChat,
);

function render(view: View): void {
  const text = statusText(view.link);
  title.textContent = text.title;
  detail.textContent = text.detail;
  const link = view.link;
  form.hidden = !(link.kind === "unpaired" || link.kind === "revoked");
  retry.hidden = link.kind !== "unreachable";
  unpair.hidden = !(link.kind === "paired" || link.kind === "unreachable");
  for (const button of [retry, unpair, submit]) button.disabled = view.busy;
  error.hidden = !view.error;
  error.textContent = view.error ?? "";
  const canChat = link.kind === "paired" && link.granted.includes("chat");
  chatSection.hidden = !canChat;
  if (canChat) void chat.open(link.pairing);
  else if (link.kind === "unpaired" || link.kind === "revoked") chat.close();
}

const agent = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData;
const state = new PanelState(
  {
    storage: chrome.storage.local,
    fetch: (url, init) => fetch(url, init),
    requestOrigin: (pattern) => chrome.permissions.request({ origins: [pattern] }),
    now: () => Date.now(),
    platform: agent?.platform || undefined,
  },
  render,
);

form.addEventListener("submit", (event) => {
  event.preventDefault();
  void state.pair(input.value).then(() => {
    if (state.view.link.kind === "paired") input.value = "";
  });
});
retry.addEventListener("click", () => void state.refresh());
unpair.addEventListener("click", () => void state.unpair());

composer.addEventListener("submit", (event) => {
  event.preventDefault();
  const text = message.value;
  void chat.send(text, attach.checked).then((sent) => {
    if (sent) {
      message.value = "";
      attach.checked = false;
    }
  });
});
message.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    composer.requestSubmit();
  }
});
newChat.addEventListener("click", () => void chat.newChat());

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === "local" && PAIRING_KEY in changes) void state.refresh();
});

element("version").textContent = `v${chrome.runtime.getManifest().version}`;
render(state.view);
renderChat(chat.view);
void state.refresh();
setInterval(() => void state.refresh(), CHECK_EVERY_MS);
