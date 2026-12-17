// The extension's service worker: opens the side panel from the toolbar,
// and takes captures from the right-click menu (#582).

import { CAPTURE_KEY, MENUS, kindOfMenu, take } from "./lib/capture.js";
import { readPage } from "./lib/page.js";
import { openPanelFromToolbar } from "./lib/panel-behavior.js";

async function addMenus(): Promise<void> {
  await chrome.contextMenus.removeAll();
  for (const menu of MENUS) chrome.contextMenus.create({ id: menu.id, title: menu.title, contexts: menu.contexts });
}

chrome.runtime.onInstalled.addListener(() => {
  void openPanelFromToolbar(chrome.sidePanel);
  void addMenus();
});

chrome.runtime.onStartup.addListener(() => {
  void openPanelFromToolbar(chrome.sidePanel);
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  const kind = kindOfMenu(String(info.menuItemId));
  if (!kind || tab?.id === undefined || tab.windowId === undefined) return;
  const tabId = tab.id;
  const windowId = tab.windowId;
  // Opening the panel needs the click, so it comes before anything awaited.
  void chrome.sidePanel.open({ windowId });
  void (async () => {
    const capture = await take(kind, { title: tab.title, url: tab.url ?? info.pageUrl }, info.selectionText, {
      readPage: async () => {
        const [injected] = await chrome.scripting.executeScript({ target: { tabId }, func: readPage });
        return injected?.result;
      },
      screenshot: () => chrome.tabs.captureVisibleTab(windowId, { format: "jpeg", quality: 80 }),
    });
    await chrome.storage.session.set({ [CAPTURE_KEY]: { ...capture, at: Date.now() } });
  })();
});
