// The side panel's chat: which host chat it shows, the live stream of
// that chat's events, and sending, kept apart from the page so it can be
// tested without Chrome.

import { answerApproval, backoff, createChat, follow, sendMessage, type Decision, type StreamEnd } from "./chat.js";
import type { Fetch, Pairing } from "./pairing.js";
import type { Image } from "./capture.js";
import { withPage, type PageContext } from "./page.js";
import type { Storage } from "./store.js";
import { EMPTY, apply, sent, unsent, type Transcript } from "./transcript.js";
import { t } from "./i18n.js";

export const CHAT_KEY = "chat";

export interface ChatDeps {
  storage: Storage;
  fetch: Fetch;
  /** Reads the page in the current tab; must run inside the click. */
  readPage(): Promise<PageContext | { error: string }>;
  sleep(ms: number): Promise<void>;
}

export interface ChatView {
  transcript: Transcript;
  error?: string;
  busy: boolean;
}

interface Stored {
  host: string;
  session: string;
}

function stored(value: unknown): Stored | undefined {
  const v = value as Partial<Stored> | undefined;
  return typeof v?.host === "string" && typeof v.session === "string" ? { host: v.host, session: v.session } : undefined;
}

export class ChatState {
  view: ChatView = { transcript: EMPTY, busy: false };
  session: string | undefined;
  private pairing: Pairing | undefined;
  private stream: AbortController | undefined;
  /** Resolves when the current stream stops for good; for tests. */
  following: Promise<void> = Promise.resolve();

  constructor(
    private readonly deps: ChatDeps,
    private readonly render: (view: ChatView) => void,
  ) {}

  private set(view: Partial<ChatView>): void {
    this.view = { ...this.view, ...view };
    this.render(this.view);
  }

  /** Shows the chat this browser last used with `pairing`'s host, if any. */
  async open(pairing: Pairing): Promise<void> {
    if (this.pairing?.token === pairing.token && this.stream) return;
    this.pairing = pairing;
    const items = await this.deps.storage.get(CHAT_KEY);
    const last = stored(items[CHAT_KEY]);
    if (last && last.host === pairing.host) this.watch(last.session);
  }

  /** Stops showing a chat, when the browser is unpaired. */
  close(): void {
    this.stream?.abort();
    this.stream = undefined;
    this.pairing = undefined;
    this.session = undefined;
    this.set({ transcript: EMPTY, error: undefined, busy: false });
  }

  /** Starts a fresh chat with the next message. */
  async newChat(): Promise<void> {
    this.stream?.abort();
    this.stream = undefined;
    this.session = undefined;
    await this.deps.storage.remove(CHAT_KEY);
    this.set({ transcript: EMPTY, error: undefined });
  }

  /** Sends `text`, with the current page when `attach` is set. */
  async send(text: string, attach: boolean): Promise<boolean> {
    const pairing = this.pairing;
    if (!pairing || text.trim() === "") return false;
    this.set({ busy: true, error: undefined });
    let page: PageContext | undefined;
    if (attach) {
      // Chrome may ask the user here, so this is the first thing awaited.
      const read = await this.deps.readPage();
      if ("error" in read) {
        this.set({ busy: false, error: read.error });
        return false;
      }
      page = read;
    }
    return this.deliver(pairing, withPage(text.trim(), page), []);
  }

  /** Answers the approval the run waits on, from the panel (#583). */
  async answer(decision: Decision): Promise<boolean> {
    const pairing = this.pairing;
    const asking = this.view.transcript.asking;
    if (!pairing || !this.session || !asking) return false;
    this.set({ busy: true, error: undefined });
    const result = await answerApproval(this.deps.fetch, pairing, this.session, asking.callId, decision);
    if (!result.ok) {
      this.set({ busy: false, error: result.error });
      return false;
    }
    const transcript = this.view.transcript;
    this.set({
      busy: false,
      transcript: transcript.asking?.callId === asking.callId ? { ...transcript, asking: undefined } : transcript,
    });
    return true;
  }

  /** Sends a capture to the chat (#582), as text and any screenshot. */
  async sendCapture(text: string, images: Image[]): Promise<boolean> {
    const pairing = this.pairing;
    if (!pairing) return false;
    this.set({ busy: true, error: undefined });
    return this.deliver(pairing, text, images);
  }

  private async deliver(pairing: Pairing, message: string, images: Image[]): Promise<boolean> {
    if (!this.session) {
      const made = await createChat(this.deps.fetch, pairing);
      if (!made.ok) {
        this.set({ busy: false, error: made.error });
        return false;
      }
      await this.deps.storage.set({ [CHAT_KEY]: { host: pairing.host, session: made.id } });
      this.watch(made.id);
    }
    this.set({ transcript: sent(this.view.transcript, message) });
    const result = await sendMessage(this.deps.fetch, pairing, this.session!, message, images);
    if (!result.ok) {
      this.set({ busy: false, error: result.error, transcript: unsent(this.view.transcript, message) });
      return false;
    }
    this.set({ busy: false });
    return true;
  }

  /** Follows `session`'s events, reconnecting after a drop. */
  private watch(session: string): void {
    const pairing = this.pairing!;
    this.stream?.abort();
    const stream = new AbortController();
    this.stream = stream;
    this.session = session;
    this.set({ transcript: EMPTY, error: undefined });
    this.following = (async () => {
      let drops = 0;
      for (;;) {
        const end: StreamEnd = await follow(
          this.deps.fetch,
          pairing,
          session,
          this.view.transcript.last,
          (event) => {
            drops = 0;
            if (this.stream === stream) this.set({ transcript: apply(this.view.transcript, event) });
          },
          stream.signal,
        );
        if (stream.signal.aborted || end.kind === "closed") return;
        if (end.kind === "refused") {
          if (end.status === 404) await this.newChat();
          else this.set({ error: t("extension.chat.chatOff") });
          return;
        }
        await this.deps.sleep(backoff(drops++));
        if (stream.signal.aborted) return;
      }
    })();
  }
}
