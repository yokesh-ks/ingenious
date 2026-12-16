import { type MessageKey, t } from "@/i18n";
/** The panel's tabs. Start is a doorway: a page opened from it takes its
 * place, and New tab brings it back. */

export type TabKind =
  | "start"
  | "files"
  | "changes"
  | "terminal"
  | "file"
  | "log"
  | "preview"
  | "browser";

export interface PanelTab {
  id: string;
  kind: TabKind;
  /** A file tab's path, relative to the project. */
  path?: string;
  /** The line a file tab was last asked to show. */
  line?: number;
  /** Counts the times a file tab was asked to show something. */
  revision?: number;
  /** A terminal's shell: `undefined` until known, `null` for the server's default. */
  shell?: TabShell | null;
  /** A name the user gave the tab. */
  title?: string;
  /** A preview tab's port; `undefined` until the user enters one. */
  port?: number;
  /** A preview tab's page inside the app, starting with `/`; the app's
   * root when absent. */
  page?: string;
}

export interface TabShell {
  name: string;
  path: string;
}

export interface PanelTabs {
  tabs: PanelTab[];
  active: string;
  /** Next number for a tab id, so ids are never reused. */
  next: number;
}

const make = (state: PanelTabs, kind: TabKind): [PanelTab, number] => [
  { id: `${kind}-${state.next}`, kind },
  state.next + 1,
];

export function initialTabs(next = 1): PanelTabs {
  const id = `start-${next}`;
  return { tabs: [{ id, kind: "start" }], active: id, next: next + 1 };
}

const isStart = (tab: PanelTab | undefined) => tab?.kind === "start";
const activeTab = (state: PanelTabs) => state.tabs.find((t) => t.id === state.active);

/** Files, Changes and Browser open once; a terminal or a preview opens as often as asked. */
export function openTab(state: PanelTabs, kind: Exclude<TabKind, "start" | "file">): PanelTabs {
  const current = activeTab(state);
  const existing =
    kind === "terminal" || kind === "preview" ? undefined : state.tabs.find((t) => t.kind === kind);
  if (existing) {
    return {
      ...state,
      tabs: isStart(current) ? state.tabs.filter((t) => t.id !== current?.id) : state.tabs,
      active: existing.id,
    };
  }
  if (isStart(current) && current) {
    const [tab, next] = make(state, kind);
    return {
      tabs: state.tabs.map((t) => (t.id === current.id ? tab : t)),
      active: tab.id,
      next,
    };
  }
  return appendTab(state, kind);
}

function appendTab(state: PanelTabs, kind: TabKind): PanelTabs {
  const [tab, next] = make(state, kind);
  return { tabs: [...state.tabs, tab], active: tab.id, next };
}

export interface OpenFileOptions {
  line?: number;
  /** Show the file in the active file tab's place. */
  replace?: boolean;
}

/** One tab per file: a file already open is selected. Otherwise the file
 * takes the place of Start, or of the active file when `replace` is set,
 * and is added at the end if neither applies. */
export function openFile(state: PanelTabs, path: string, options: OpenFileOptions = {}): PanelTabs {
  const { line, replace = false } = options;
  const current = activeTab(state);
  const existing = state.tabs.find((t) => t.kind === "file" && t.path === path);
  if (existing) {
    const shown = { ...existing, line, revision: (existing.revision ?? 0) + 1 };
    return {
      ...state,
      tabs: state.tabs
        .filter((t) => !(isStart(current) && t.id === current?.id))
        .map((t) => (t.id === existing.id ? shown : t)),
      active: existing.id,
    };
  }
  if (replace && current?.kind === "file") {
    const shown = { ...current, path, line, revision: (current.revision ?? 0) + 1 };
    return { ...state, tabs: state.tabs.map((t) => (t.id === current.id ? shown : t)) };
  }
  const [made, next] = make(state, "file");
  const tab = { ...made, path, line, revision: 1 };
  if (isStart(current) && current) {
    return {
      tabs: state.tabs.map((t) => (t.id === current.id ? tab : t)),
      active: tab.id,
      next,
    };
  }
  return { tabs: [...state.tabs, tab], active: tab.id, next };
}

/** A preview's page as a tab keeps it: absent for the app's root. */
const pageField = (page?: string) => (page && page !== "/" ? { page } : {});

/** One tab per previewed port: a port already shown is selected, and moves
 * to `page` when one is given. Otherwise its preview takes the place of
 * Start, and is added at the end if Start is not showing. */
export function openPreview(state: PanelTabs, port: number, page?: string): PanelTabs {
  const current = activeTab(state);
  const existing = state.tabs.find((t) => t.kind === "preview" && t.port === port);
  if (existing) {
    return {
      ...state,
      tabs: state.tabs
        .filter((t) => !(isStart(current) && t.id === current?.id))
        .map((t) => (t.id === existing.id && page !== undefined ? withPage(t, page) : t)),
      active: existing.id,
    };
  }
  const [made, next] = make(state, "preview");
  const tab = { ...made, port, ...pageField(page) };
  if (isStart(current) && current) {
    return {
      tabs: state.tabs.map((t) => (t.id === current.id ? tab : t)),
      active: tab.id,
      next,
    };
  }
  return { tabs: [...state.tabs, tab], active: tab.id, next };
}

/** A preview tab moved to `page`. */
export function withPage(tab: PanelTab, page: string): PanelTab {
  const { page: _old, ...rest } = tab;
  return { ...rest, ...pageField(page) };
}

export const activate = (state: PanelTabs, id: string): PanelTabs => ({ ...state, active: id });

/** New tab appears only while no Start tab is open. */
export const canAddStart = (state: PanelTabs) => !state.tabs.some((t) => t.kind === "start");

export const addStart = (state: PanelTabs): PanelTabs =>
  canAddStart(state) ? appendTab(state, "start") : state;

/** Everything can close except a Start tab with nothing beside it. */
export const canClose = (state: PanelTabs, tab: PanelTab) =>
  !(tab.kind === "start" && state.tabs.length === 1);

export function closeTab(state: PanelTabs, id: string): PanelTabs {
  const index = state.tabs.findIndex((t) => t.id === id);
  if (index === -1) return state;
  const tabs = state.tabs.filter((t) => t.id !== id);
  if (tabs.length === 0) return initialTabs(state.next);
  if (state.active !== id) return { ...state, tabs };
  return { ...state, tabs, active: (tabs[index] ?? tabs[index - 1]).id };
}

const TITLES: Record<TabKind, MessageKey> = {
  start: "workspacePanel.tab.start",
  files: "workspacePanel.tab.files",
  changes: "workspacePanel.tab.changes",
  terminal: "workspacePanel.tab.terminal",
  file: "workspacePanel.tab.file",
  log: "workspacePanel.tab.sessionLog",
  preview: "workspacePanel.tab.preview",
  browser: "workspacePanel.tab.browser",
};

/** A tab's title: the name the user gave it, its file or its shell. Terminals
 * whose shell is unknown are numbered in the order they opened. */
export function titleOf(state: PanelTabs, tab: PanelTab): string {
  if (tab.title) return tab.title;
  if (tab.kind === "terminal" && tab.shell) return tab.shell.name;
  if (tab.kind === "file" && tab.path) return tab.path.split("/").pop() ?? tab.path;
  if (tab.kind === "preview" && tab.port)
    return t("workspacePanel.tab.previewPort", { port: tab.port });
  if (tab.kind !== "terminal") return t(TITLES[tab.kind]);
  const position = state.tabs.filter((t) => t.kind === "terminal").indexOf(tab);
  return position === 0
    ? t("workspacePanel.tab.terminal")
    : t("workspacePanel.tab.terminalNumber", { number: position + 1 });
}
