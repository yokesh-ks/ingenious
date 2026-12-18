// The side panel page: draws the pairing state and the chat, and wires
// their buttons.

import { ACTIONS_KEY, Bridge, actionsOn, clickIn, describeCall, setActions, typeIn, type BridgeState, type Socket, type Target as ActionTarget } from "../lib/actions.js";
import { CAPTURE_KEY, type Target } from "../lib/capture.js";
import { CaptureState, type CaptureView } from "../lib/capture-state.js";
import { ChatState, type ChatView } from "../lib/chat-state.js";
import { PanelState, type View } from "../lib/controller.js";
import { applyStrings } from "../lib/dom-strings.js";
import { LANGUAGE_KEY, loadStrings, t } from "../lib/i18n.js";
import { storedLanguage, syncLanguage } from "../lib/language.js";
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
const captureSection = element("capture");
const captureTitle = element("capture-title");
const captureSource = element("capture-source");
const captureImage = element<HTMLImageElement>("capture-image");
const captureText = element("capture-text");
const captureError = element("capture-error");
const captureTargets = element<HTMLFieldSetElement>("capture-targets");
const captureSaved = element("capture-saved");
const captureOpen = element<HTMLButtonElement>("capture-open");
const captureDiscard = element<HTMLButtonElement>("capture-discard");
const captureSend = element<HTMLButtonElement>("capture-send");
const approval = element("approval");
const approvalTitle = element("approval-title");
const approvalDetail = element("approval-detail");
const approvalAllow = element<HTMLButtonElement>("approval-allow");
const approvalDeny = element<HTMLButtonElement>("approval-deny");
const actionsSection = element("actions");
const actionsToggle = element<HTMLInputElement>("actions-toggle");
const actionsStatus = element("actions-status");

/** The pages browser actions may work on; asked for when they're turned on. */
const PAGE_ORIGINS = ["http://*/*", "https://*/*"];

async function readCurrentPage(): Promise<PageContext | { error: string }> {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (tab?.id === undefined) return { error: t("extension.page.noPage") };
  if (!readable(tab.url)) return { error: t("extension.page.notReadable") };
  try {
    const [injected] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: readPage });
    if (injected?.result) return injected.result;
  } catch {
    // No access to this tab yet.
  }
  return { error: t("extension.page.noAccess") };
}

async function currentTabId(): Promise<number> {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  // i18n: not translatable (read by the agent)
  if (tab?.id === undefined) throw new Error("No tab is open");
  return tab.id;
}

async function inTab<A extends unknown[]>(func: (...args: A) => { output: string; is_error?: boolean }, ...args: A) {
  const tabId = await currentTabId();
  const [injected] = await chrome.scripting.executeScript({ target: { tabId }, func, args });
  // i18n: not translatable (read by the agent)
  return injected?.result ?? { output: "The page didn't answer", is_error: true };
}

const bridge = new Bridge(
  {
    // A WebSocket has every part of Socket; only its handler types are wider.
    connect: (url) => new WebSocket(url) as unknown as Socket,
    sleep: (ms) => new Promise((done) => setTimeout(done, ms)),
    tab: {
      read: readCurrentPage,
      open: async (url) => {
        await chrome.tabs.update(await currentTabId(), { url });
        // i18n: not translatable (read by the agent)
        return { output: `Opened ${url}` };
      },
      click: (target: ActionTarget) => inTab(clickIn, target),
      type: (target: ActionTarget, value: string, enter: boolean) => inTab(typeIn, target, value, enter),
    },
  },
  (bridgeState) => renderActions(bridgeState),
);

const ACTION_STATUS: Record<BridgeState, string> = {
  off: "extension.actions.off",
  connecting: "extension.actions.connecting",
  on: "extension.actions.on",
  refused: "extension.actions.refused",
};

function renderActions(bridgeState: BridgeState, note?: string): void {
  actionsStatus.textContent = note ?? t(ACTION_STATUS[bridgeState]);
}

/** Offers the browser's tools to the host when they're on and the panel can chat. */
async function syncActions(): Promise<void> {
  const link = state.view.link;
  const on = await actionsOn(chrome.storage.local);
  actionsToggle.checked = on;
  if (on && link.kind === "paired" && link.granted.includes("chat")) bridge.start(link.pairing);
  else bridge.stop();
  renderActions(bridge.state);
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
      note.textContent = t("extension.chat.pageAttached", { page });
      item.append(note);
    }
    return item;
  });
  if (view.transcript.running) items.push(bubble("working", t("extension.chat.working")));
  messages.replaceChildren(...items);
  if (atBottom) chatSection.scrollIntoView({ block: "end" });
  chatError.hidden = !view.error;
  chatError.textContent = view.error ?? "";
  send.disabled = view.busy;
  renderApproval(view);
  newChat.disabled = view.busy || view.transcript.bubbles.length === 0;
}

function renderApproval(view: ChatView): void {
  const asking = view.transcript.asking;
  approval.hidden = !asking;
  if (!asking) return;
  const call = describeCall(asking.command);
  if (call?.tool === "navigate") approvalTitle.textContent = t("extension.approval.navigate");
  else if (call?.tool === "click") approvalTitle.textContent = t("extension.approval.click");
  else if (call?.tool === "type") approvalTitle.textContent = t("extension.approval.type");
  else approvalTitle.textContent = t("extension.approval.command");
  approvalDetail.textContent = !call
    ? asking.command
    : call.tool === "type"
      ? `${call.value} → ${call.target}`
      : call.url || call.target || asking.command;
  approvalAllow.disabled = view.busy;
  approvalDeny.disabled = view.busy;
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

const KIND_TITLES = {
  page: "extension.capture.kindPage",
  selection: "extension.capture.kindSelection",
  screenshot: "extension.capture.kindScreenshot",
} as const;

function chosenTarget(): Target {
  const checked = captureTargets.querySelector<HTMLInputElement>("input[name=capture-target]:checked");
  const value = checked?.value;
  return value === "artifact" || value === "inbox" ? value : "chat";
}

function pairedPairing() {
  const link = state.view.link;
  return link.kind === "paired" ? link : undefined;
}

function renderCapture(view: CaptureView): void {
  const capture = view.capture;
  captureSection.hidden = !capture && !view.error && !view.saved;
  captureTitle.textContent = capture
    ? t("extension.capture.heading", { kind: t(KIND_TITLES[capture.kind]), title: capture.title || capture.url })
    : "";
  captureSource.textContent = capture ? capture.url : "";
  captureSource.hidden = !capture;
  captureImage.hidden = !capture?.image;
  if (capture?.image) {
    captureImage.src = `data:${capture.image.media_type};base64,${capture.image.data}`;
    captureImage.alt = t("extension.capture.screenshotAlt", { title: capture.title || capture.url });
  } else {
    captureImage.removeAttribute("src");
  }
  captureText.hidden = !capture?.text;
  captureText.textContent = capture?.text ? capture.text.slice(0, 600) : "";
  captureError.hidden = !view.error;
  captureError.textContent = view.error ?? "";
  captureTargets.hidden = !capture;
  const linked = pairedPairing();
  const chatInput = captureTargets.querySelector<HTMLInputElement>("input[value=chat]");
  if (chatInput) chatInput.disabled = !linked?.granted.includes("chat");
  captureSaved.hidden = !view.saved;
  captureSaved.textContent = view.saved
    ? view.saved.inbox
      ? t("extension.capture.savedInbox")
      : t("extension.capture.savedArtifact")
    : "";
  captureOpen.hidden = !view.saved;
  captureSend.hidden = !capture;
  captureSend.disabled = view.busy || !linked;
  captureDiscard.disabled = view.busy;
  captureDiscard.textContent = capture ? t("extension.capture.discard") : t("extension.capture.close");
}

const captures = new CaptureState(
  {
    storage: chrome.storage.session,
    fetch: (url, init) => fetch(url, init),
    sendToChat: (text, images) => chat.sendCapture(text, images),
  },
  renderCapture,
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
  actionsSection.hidden = !canChat;
  void syncActions();
  if (canChat) void chat.open(link.pairing);
  else if (link.kind === "unpaired" || link.kind === "revoked") chat.close();
  renderCapture(captures.view);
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
retry.addEventListener("click", () => void refresh());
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
approvalAllow.addEventListener("click", () => void chat.answer("approve"));
approvalDeny.addEventListener("click", () => void chat.answer("deny"));

actionsToggle.addEventListener("change", () => {
  if (!actionsToggle.checked) {
    void setActions(chrome.storage.local, false);
    return;
  }
  // Chrome asks the user here, so this is the first thing awaited.
  void chrome.permissions.request({ origins: PAGE_ORIGINS }).then(async (granted) => {
    if (!granted) {
      actionsToggle.checked = false;
      renderActions("off", t("extension.actions.noAccess"));
      return;
    }
    await setActions(chrome.storage.local, true);
  });
});

captureSend.addEventListener("click", () => {
  void captures.send(chosenTarget(), pairedPairing()?.pairing);
});
captureDiscard.addEventListener("click", () => void captures.discard());
captureOpen.addEventListener("click", () => {
  const saved = captures.view.saved;
  if (saved) void chrome.tabs.create({ url: saved.url });
});

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === "local" && PAIRING_KEY in changes) void refresh();
  if (area === "local" && ACTIONS_KEY in changes) void syncActions();
  if (area === "local" && LANGUAGE_KEY in changes) void showStrings().then(redraw);
  if (area === "session" && CAPTURE_KEY in changes) captures.show(changes[CAPTURE_KEY]!.newValue);
});

/** Checks the link, then follows the language chosen on the host. */
async function refresh(): Promise<void> {
  await state.refresh();
  const link = state.view.link;
  if (link.kind === "paired") await syncLanguage((url, init) => fetch(url, init), chrome.storage.local, link.pairing);
}

/** Loads the language to show and fills the page's own words. */
async function showStrings(): Promise<void> {
  await loadStrings({
    readJson: async (path) => (await fetch(chrome.runtime.getURL(path))).json(),
    hostChoice: () => storedLanguage(chrome.storage.local),
    browser: chrome.i18n.getUILanguage(),
  });
  applyStrings(document);
}

function redraw(): void {
  render(state.view);
  renderChat(chat.view);
}

// i18n: not translatable
element("version").textContent = `v${chrome.runtime.getManifest().version}`;
await showStrings();
redraw();
void captures.load();
void refresh();
setInterval(() => void refresh(), CHECK_EVERY_MS);
