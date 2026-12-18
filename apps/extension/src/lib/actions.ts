// Browser actions (#583): while the side panel is open and the user has
// turned them on, the panel offers the agent tools for the current tab
// over the host's browser bridge, `/api/browser-bridge`
// (docs/toolsets.md). Reading the tab needs no approval;
// clicking, typing and opening an address are asked about every time, in
// every approval mode, and the host records each action.

import type { Pairing } from "./pairing.js";
import type { Storage } from "./store.js";
import { MAX_PAGE_TEXT, type PageContext } from "./page.js";

/** Where the user's choice to let agents use this browser is kept. */
export const ACTIONS_KEY = "browserActions";

/** The name the bridge registers under; the host takes no other. */
export const BRIDGE_NAME = "browser";

export interface ToolDef {
  name: string;
  description: string;
  always_ask: boolean;
  input_schema: Record<string, unknown>;
}

const TARGET = {
  type: "object",
  properties: {
    selector: { type: "string", description: "A CSS selector for the element" },
    // i18n: not translatable (read by the agent)
    text: { type: "string", description: "Or the visible text of a link, button or field label" },
  },
};

// i18n: not translatable
export const TOOLS: readonly ToolDef[] = [
  {
    name: "read_tab",
    description: "Read the title, address and text of the tab open in the user's browser",
    always_ask: false,
    input_schema: { type: "object", properties: {} },
  },
  {
    name: "navigate",
    description: "Open an http or https address in the user's current tab",
    always_ask: true,
    input_schema: { type: "object", properties: { url: { type: "string" } }, required: ["url"] },
  },
  {
    name: "click",
    description: "Click an element on the page in the user's current tab, found by selector or visible text",
    always_ask: true,
    input_schema: TARGET,
  },
  {
    name: "type",
    description: "Type text into a field on the page in the user's current tab, found by selector or label, and press Enter if asked",
    always_ask: true,
    input_schema: {
      type: "object",
      properties: {
        ...TARGET.properties,
        // i18n: not translatable (read by the agent)
        value: { type: "string", description: "The text to type" },
        enter: { type: "boolean", description: "Press Enter afterwards" },
      },
      required: ["value"],
    },
  },
];

export interface Outcome {
  output: string;
  is_error?: boolean;
}

export interface Target {
  selector?: string;
  text?: string;
}

/** Runs in the page, so it must use nothing from outside itself. */
export function clickIn(target: Target): Outcome {
  const wanted = (target.text ?? "").trim().toLowerCase();
  let found: Element | null = null;
  if (target.selector) {
    try {
      found = document.querySelector(target.selector);
    } catch {
      return { output: `"${target.selector}" is not a valid selector`, is_error: true };
    }
  } else if (wanted) {
    const candidates = document.querySelectorAll("a, button, input[type=submit], input[type=button], [role=button], [role=link], summary, label");
    for (const element of Array.from(candidates)) {
      const shown = ((element as HTMLElement).innerText || (element as HTMLInputElement).value || element.getAttribute("aria-label") || "").trim().toLowerCase();
      if (shown === wanted || (!found && shown.includes(wanted))) {
        found = element;
        if (shown === wanted) break;
      }
    }
  }
  // i18n: not translatable (read by the agent)
  if (!found) return { output: "No such element on the page", is_error: true };
  (found as HTMLElement).scrollIntoView({ block: "center" });
  (found as HTMLElement).click();
  const name = ((found as HTMLElement).innerText || found.getAttribute("aria-label") || found.tagName).trim().slice(0, 80);
  return { output: `Clicked ${name}` };
}

/** Runs in the page, so it must use nothing from outside itself. */
export function typeIn(target: Target, value: string, enter: boolean): Outcome {
  let field: Element | null = null;
  if (target.selector) {
    try {
      field = document.querySelector(target.selector);
    } catch {
      return { output: `"${target.selector}" is not a valid selector`, is_error: true };
    }
  } else if (target.text) {
    const wanted = target.text.trim().toLowerCase();
    for (const label of Array.from(document.querySelectorAll("label"))) {
      if (label.innerText.trim().toLowerCase().includes(wanted)) {
        field = label.control ?? null;
        if (field) break;
      }
    }
    if (!field) {
      for (const input of Array.from(document.querySelectorAll("input, textarea"))) {
        const hint = (input.getAttribute("placeholder") || input.getAttribute("aria-label") || input.getAttribute("name") || "").toLowerCase();
        if (hint.includes(wanted)) {
          field = input;
          break;
        }
      }
    }
  } else {
    field = document.activeElement;
  }
  const input = field as HTMLInputElement | HTMLTextAreaElement | null;
  // i18n: not translatable (read by the agent)
  if (!input || !("value" in input)) return { output: "No such field on the page", is_error: true };
  if (input instanceof HTMLInputElement && input.type === "password") {
    // i18n: not translatable (read by the agent)
    return { output: "Passwords are typed by the user, not the agent", is_error: true };
  }
  input.focus();
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  if (enter) {
    const press = { key: "Enter", code: "Enter", bubbles: true };
    input.dispatchEvent(new KeyboardEvent("keydown", press));
    input.dispatchEvent(new KeyboardEvent("keyup", press));
    input.form?.requestSubmit();
  }
  // i18n: not translatable (read by the agent)
  return { output: enter ? "Typed and pressed Enter" : "Typed" };
}

/** What the agent gets back from reading the tab. */
export function describePage(page: PageContext): string {
  const text = page.text.trim().replace(/\n{3,}/g, "\n\n");
  const cut = text.length > MAX_PAGE_TEXT ? `${text.slice(0, MAX_PAGE_TEXT)}\n[…the rest of the page was left out]` : text;
  return `${page.title}\n${page.url}\n\n${cut}`;
}

/** Only ordinary web addresses may be opened. */
export function openable(url: unknown): url is string {
  if (typeof url !== "string") return false;
  try {
    const parsed = new URL(url);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

/** The tab the actions work on, and how to act in it. */
export interface Tab {
  /** Reads the current tab, or says why it can't. */
  read(): Promise<PageContext | { error: string }>;
  open(url: string): Promise<Outcome>;
  click(target: Target): Promise<Outcome>;
  type(target: Target, value: string, enter: boolean): Promise<Outcome>;
}

function target(args: Record<string, unknown>): Target {
  return {
    selector: typeof args.selector === "string" && args.selector !== "" ? args.selector : undefined,
    text: typeof args.text === "string" && args.text !== "" ? args.text : undefined,
  };
}

/** Does what the agent asked in the tab. */
export async function run(tab: Tab, tool: string, args: Record<string, unknown>): Promise<Outcome> {
  switch (tool) {
    case "read_tab": {
      const page = await tab.read();
      return "error" in page ? { output: page.error, is_error: true } : { output: describePage(page) };
    }
    case "navigate":
      // i18n: not translatable (read by the agent)
      return openable(args.url) ? tab.open(args.url) : { output: "Only http and https addresses can be opened", is_error: true };
    case "click": {
      const where = target(args);
      // i18n: not translatable (read by the agent)
      if (!where.selector && !where.text) return { output: "Say which element: a selector or its text", is_error: true };
      return tab.click(where);
    }
    case "type":
      // i18n: not translatable (read by the agent)
      if (typeof args.value !== "string") return { output: "Say what to type", is_error: true };
      return tab.type(target(args), args.value, args.enter === true);
    default:
      // i18n: not translatable (read by the agent)
      return { output: `No browser tool called ${tool}`, is_error: true };
  }
}

/** The bridge's address on the paired host, with the device's token. */
export function bridgeUrl(pairing: Pairing): string {
  const url = new URL("/api/browser-bridge", pairing.host);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  url.searchParams.set("access_token", pairing.token);
  return url.toString();
}

/** The part of a WebSocket the bridge uses. */
export interface Socket {
  send(text: string): void;
  close(): void;
  onopen: (() => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  onclose: (() => void) | null;
}

export type BridgeState = "off" | "connecting" | "on" | "refused";

export interface BridgeDeps {
  connect(url: string): Socket;
  tab: Tab;
  sleep(ms: number): Promise<void>;
}

/** Keeps the browser's tools offered to the host while turned on. */
export class Bridge {
  state: BridgeState = "off";
  private socket: Socket | undefined;
  private pairing: Pairing | undefined;
  private drops = 0;
  /** Resolves when the bridge stops reconnecting; for tests. */
  stopped: Promise<void> = Promise.resolve();

  constructor(
    private readonly deps: BridgeDeps,
    private readonly changed: (state: BridgeState) => void,
  ) {}

  private set(state: BridgeState): void {
    if (this.state === state) return;
    this.state = state;
    this.changed(state);
  }

  /** Offers the tools to `pairing`'s host until stopped. */
  start(pairing: Pairing): void {
    if (this.pairing?.token === pairing.token && this.socket) return;
    this.stop();
    this.pairing = pairing;
    this.drops = 0;
    this.connect();
  }

  /** Takes the tools back. */
  stop(): void {
    this.pairing = undefined;
    const socket = this.socket;
    this.socket = undefined;
    socket?.close();
    this.set("off");
  }

  private connect(): void {
    const pairing = this.pairing;
    if (!pairing) return;
    this.set("connecting");
    const socket = this.deps.connect(bridgeUrl(pairing));
    this.socket = socket;
    let registered = false;
    socket.onopen = () => {
      socket.send(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "register", params: { name: BRIDGE_NAME, tools: TOOLS } }));
    };
    socket.onmessage = (event) => {
      if (this.socket !== socket || typeof event.data !== "string") return;
      let message: { id?: unknown; method?: unknown; result?: unknown; error?: unknown; params?: { tool?: unknown; arguments?: unknown } };
      try {
        message = JSON.parse(event.data);
      } catch {
        return;
      }
      if (message.id === 1 && message.method === undefined) {
        registered = message.result !== undefined;
        this.drops = 0;
        this.set(registered ? "on" : "refused");
        if (!registered) this.giveUp(socket);
        return;
      }
      if (message.method === "call" && message.id !== undefined) {
        const tool = typeof message.params?.tool === "string" ? message.params.tool : "";
        const args = (message.params?.arguments ?? {}) as Record<string, unknown>;
        void this.answer(socket, message.id, tool, args);
      }
    };
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = undefined;
      // A host that never let the socket open, or closed it before taking
      // the tools, refused the device; a dropped bridge tries again.
      if (!registered && this.drops >= 2) {
        this.set("refused");
        this.pairing = undefined;
        return;
      }
      this.set("connecting");
      const wait = Math.min(30_000, 1_000 * 2 ** this.drops++);
      this.stopped = this.deps.sleep(wait).then(() => {
        if (this.pairing === pairing && !this.socket) this.connect();
      });
    };
  }

  private giveUp(socket: Socket): void {
    this.socket = undefined;
    this.pairing = undefined;
    socket.close();
  }

  private async answer(socket: Socket, id: unknown, tool: string, args: Record<string, unknown>): Promise<void> {
    let outcome: Outcome;
    try {
      outcome = await run(this.deps.tab, tool, args);
    } catch (error) {
      outcome = { output: error instanceof Error ? error.message : String(error), is_error: true };
    }
    if (this.socket === socket) socket.send(JSON.stringify({ jsonrpc: "2.0", id, result: outcome }));
  }
}

/** Whether the user turned browser actions on. */
export async function actionsOn(storage: Storage): Promise<boolean> {
  return (await storage.get(ACTIONS_KEY))[ACTIONS_KEY] === true;
}

export async function setActions(storage: Storage, on: boolean): Promise<void> {
  await storage.set({ [ACTIONS_KEY]: on });
}

/** A browser tool call as the panel shows it when asking the user. */
export interface Call {
  tool: string;
  url: string;
  target: string;
  value: string;
}

export function describeCall(command: string): Call | undefined {
  const match = /^rpc__browser__([a-z_]+) (.*)$/s.exec(command);
  if (!match) return undefined;
  let args: Record<string, unknown> = {};
  try {
    args = JSON.parse(match[2]!) as Record<string, unknown>;
  } catch {
    // Show the tool alone.
  }
  const pick = (...names: string[]) =>
    names.map((name) => args[name]).find((v): v is string => typeof v === "string" && v !== "") ?? "";
  return { tool: match[1]!, url: pick("url"), target: pick("text", "selector"), value: pick("value") };
}
