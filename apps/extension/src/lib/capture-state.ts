// The capture waiting in the side panel (#582): shown until the user sends
// it to the chat, an artifact or the inbox, or discards it. Kept apart from
// the page so it can be tested without Chrome.

import { CAPTURE_KEY, asMessage, save, type Capture, type Image, type Target } from "./capture.js";
import type { Fetch, Pairing } from "./pairing.js";
import type { Storage } from "./store.js";

export interface CaptureDeps {
  /** Where the service worker leaves a capture: chrome.storage.session. */
  storage: Storage;
  fetch: Fetch;
  /** Sends a message to the panel's chat. */
  sendToChat(text: string, images: Image[]): Promise<boolean>;
}

export interface CaptureView {
  capture?: Capture;
  /** Why the capture couldn't be taken or sent. */
  error?: string;
  busy: boolean;
  /** Where the last capture was saved, to open it. */
  saved?: { url: string; inbox: boolean };
}

function readCapture(value: unknown): Capture | { error: string } | undefined {
  const v = value as Partial<Capture> & { error?: unknown } | undefined;
  if (!v || typeof v !== "object") return undefined;
  if (typeof v.error === "string") return { error: v.error };
  if (v.kind !== "page" && v.kind !== "selection" && v.kind !== "screenshot") return undefined;
  if (typeof v.url !== "string" || typeof v.title !== "string") return undefined;
  return v as Capture;
}

export class CaptureState {
  view: CaptureView = { busy: false };

  constructor(
    private readonly deps: CaptureDeps,
    private readonly render: (view: CaptureView) => void,
  ) {}

  private set(view: Partial<CaptureView>): void {
    this.view = { ...this.view, ...view };
    this.render(this.view);
  }

  /** Shows the capture waiting in storage, if any. */
  async load(): Promise<void> {
    const items = await this.deps.storage.get(CAPTURE_KEY);
    this.show(items[CAPTURE_KEY]);
  }

  /** Shows a capture the service worker just left. */
  show(value: unknown): void {
    const read = readCapture(value);
    if (!read) {
      this.set({ capture: undefined, error: undefined });
    } else if ("error" in read) {
      this.set({ capture: undefined, error: read.error, saved: undefined });
    } else {
      this.set({ capture: read, error: undefined, saved: undefined });
    }
  }

  async discard(): Promise<void> {
    await this.deps.storage.remove(CAPTURE_KEY);
    this.set({ capture: undefined, error: undefined, saved: undefined });
  }

  /** Sends the capture where the user chose. */
  async send(target: Target, pairing: Pairing | undefined): Promise<boolean> {
    const capture = this.view.capture;
    if (!capture || !pairing) return false;
    this.set({ busy: true, error: undefined });
    if (target === "chat") {
      const { text, images } = asMessage(capture);
      const sent = await this.deps.sendToChat(text, images);
      if (!sent) {
        this.set({ busy: false });
        return false;
      }
      await this.deps.storage.remove(CAPTURE_KEY);
      this.set({ busy: false, capture: undefined });
      return true;
    }
    const result = await save(this.deps.fetch, pairing, capture, target);
    if (!result.ok) {
      this.set({ busy: false, error: result.error });
      return false;
    }
    await this.deps.storage.remove(CAPTURE_KEY);
    this.set({ busy: false, capture: undefined, saved: { url: result.saved.artifactUrl, inbox: result.saved.inbox } });
    return true;
  }
}
