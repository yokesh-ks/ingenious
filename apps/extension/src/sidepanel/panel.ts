// The side panel page.

import { statusText } from "../lib/status.js";

function show(id: string, text: string): void {
  const element = document.getElementById(id);
  if (element) element.textContent = text;
}

const status = statusText({ kind: "unpaired" });
show("status-title", status.title);
show("status-detail", status.detail);
show("version", `v${chrome.runtime.getManifest().version}`);
