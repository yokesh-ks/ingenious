// Captures from the right-click menu (#582): the page, the selected text or
// a screenshot of the visible tab. The service worker takes the capture
// while Chrome's activeTab grant from the click lasts and leaves it for the
// side panel, where the user picks where it goes: the current chat, a new
// artifact or the host's inbox. Nothing is captured without that click.

import type { Fetch, Pairing } from "./pairing.js";
import { MAX_PAGE_TEXT } from "./page.js";

export const CAPTURE_KEY = "capture";

export type CaptureKind = "page" | "selection" | "screenshot";
export type Target = "chat" | "artifact" | "inbox";

export interface Image {
  name: string;
  media_type: string;
  /** The image's bytes, base64-encoded. */
  data: string;
}

export interface Capture {
  kind: CaptureKind;
  title: string;
  /** The address of the page it came from. */
  url: string;
  text?: string;
  image?: Image;
}

/** The right-click menu items, by the capture each takes. */
export const MENUS: readonly { id: string; kind: CaptureKind; title: string; contexts: string[] }[] = [
  { id: "capture-selection", kind: "selection", title: "Send selection to Ingenious", contexts: ["selection"] },
  { id: "capture-page", kind: "page", title: "Send page to Ingenious", contexts: ["page"] },
  { id: "capture-screenshot", kind: "screenshot", title: "Send screenshot to Ingenious", contexts: ["page"] },
];

export function kindOfMenu(id: string): CaptureKind | undefined {
  return MENUS.find((m) => m.id === id)?.kind;
}

/** Splits a data URL such as captureVisibleTab gives into an image. */
export function imageFromDataUrl(url: string): Image | undefined {
  const match = /^data:image\/(png|jpeg|webp);base64,([A-Za-z0-9+/=]+)$/.exec(url);
  if (!match) return undefined;
  const type = match[1]!;
  return { name: `screenshot.${type === "jpeg" ? "jpg" : type}`, media_type: `image/${type}`, data: match[2]! };
}

function cut(text: string): string {
  const tidy = text.trim().replace(/\n{3,}/g, "\n\n");
  return tidy.length > MAX_PAGE_TEXT ? `${tidy.slice(0, MAX_PAGE_TEXT)}\n[…the rest was left out]` : tidy;
}

export interface ClickedPage {
  title?: string;
  url?: string;
}

export interface CaptureDeps {
  /** Reads the page's title, address and text in the clicked tab. */
  readPage(): Promise<{ title: string; url: string; text: string } | undefined>;
  /** A screenshot of the visible tab, as a data URL. */
  screenshot(): Promise<string | undefined>;
}

/** Takes the capture a menu item asks for. */
export async function take(
  kind: CaptureKind,
  page: ClickedPage,
  selection: string | undefined,
  deps: CaptureDeps,
): Promise<Capture | { error: string }> {
  const title = page.title ?? "";
  const url = page.url ?? "";
  if (kind === "selection") {
    if (!selection?.trim()) return { error: "Nothing was selected." };
    return { kind, title, url, text: cut(selection) };
  }
  if (kind === "page") {
    const read = await deps.readPage().catch(() => undefined);
    if (!read || !read.text.trim()) return { error: "Ingenious couldn't read this page." };
    return { kind, title: read.title || title, url: read.url || url, text: cut(read.text) };
  }
  const shot = await deps.screenshot().catch(() => undefined);
  const image = shot ? imageFromDataUrl(shot) : undefined;
  if (!image) return { error: "Ingenious couldn't take a screenshot of this page." };
  return { kind, title, url, image };
}

/** A capture as a chat message: what it is, where it came from, and the text. */
export function asMessage(capture: Capture): { text: string; images: Image[] } {
  const name = capture.title || capture.url;
  const source = `Source: ${capture.url}`;
  if (capture.kind === "screenshot") {
    return { text: `Here's a screenshot of ${name}.\n${source}`, images: capture.image ? [capture.image] : [] };
  }
  if (capture.kind === "selection") {
    const quoted = (capture.text ?? "").split("\n").map((line) => `> ${line}`).join("\n");
    return { text: `From ${name}:\n\n${quoted}\n\n${source}`, images: [] };
  }
  return { text: `Here's the page ${name}.\n${source}\n\n${capture.text ?? ""}`, images: [] };
}

export interface Saved {
  artifactUrl: string;
  inbox: boolean;
}

/** Saves a capture on the host as an artifact, or for the inbox. */
export async function save(
  fetcher: Fetch,
  pairing: Pairing,
  capture: Capture,
  target: "artifact" | "inbox",
): Promise<{ ok: true; saved: Saved } | { ok: false; error: string }> {
  try {
    const response = await fetcher(`${pairing.host}/api/captures`, {
      method: "POST",
      headers: { authorization: `Bearer ${pairing.token}`, "content-type": "application/json" },
      body: JSON.stringify({ ...capture, target }),
    });
    if (response.status === 401 || response.status === 403) {
      return { ok: false, error: "Ingenious didn't let this browser save captures. Turn on Chat for it in Settings → Remote Control." };
    }
    if (!response.ok) {
      const body = (await response.json().catch(() => ({}))) as { error?: unknown };
      const why = typeof body.error === "string" && body.error ? body.error : `it answered ${response.status}`;
      return { ok: false, error: `Ingenious couldn't save the capture: ${why}` };
    }
    const made = (await response.json()) as { artifact_url?: unknown };
    if (typeof made.artifact_url !== "string") return { ok: false, error: "Ingenious didn't say where it saved the capture." };
    return { ok: true, saved: { artifactUrl: `${pairing.host}${made.artifact_url}`, inbox: target === "inbox" } };
  } catch {
    return { ok: false, error: `Can't reach Ingenious at ${pairing.host}.` };
  }
}
