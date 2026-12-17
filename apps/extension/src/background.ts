// The extension's service worker.

import { openPanelFromToolbar } from "./lib/panel-behavior.js";

chrome.runtime.onInstalled.addListener(() => {
  void openPanelFromToolbar(chrome.sidePanel);
});

chrome.runtime.onStartup.addListener(() => {
  void openPanelFromToolbar(chrome.sidePanel);
});
