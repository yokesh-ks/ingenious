// The side panel page: draws the pairing state and wires its buttons.

import { PanelState, type View } from "../lib/controller.js";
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

function render(view: View): void {
  const text = statusText(view.link);
  title.textContent = text.title;
  detail.textContent = text.detail;
  const kind = view.link.kind;
  form.hidden = !(kind === "unpaired" || kind === "revoked");
  retry.hidden = kind !== "unreachable";
  unpair.hidden = !(kind === "paired" || kind === "unreachable");
  for (const button of [retry, unpair, submit]) button.disabled = view.busy;
  error.hidden = !view.error;
  error.textContent = view.error ?? "";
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

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === "local" && PAIRING_KEY in changes) void state.refresh();
});

element("version").textContent = `v${chrome.runtime.getManifest().version}`;
render(state.view);
void state.refresh();
setInterval(() => void state.refresh(), CHECK_EVERY_MS);
