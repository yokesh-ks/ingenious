import type { ClientMessage, ServerMessage, SessionEnvelope } from "@/protocol";

/** One message on the event socket: a host message or a session event. */
export type SocketMessage = ServerMessage | SessionEnvelope;

export type LinkStatus = "connecting" | "online" | "offline";

/** Messages delivered together, and whether the socket just came back. */
export type Batch = { messages: SocketMessage[]; reconnected: boolean };

export type SocketLike = {
  onopen: ((event: Event) => void) | null;
  onclose: ((event: CloseEvent) => void) | null;
  onerror: ((event: Event) => void) | null;
  onmessage: ((event: MessageEvent) => void) | null;
  send(data: string): void;
  close(): void;
  readonly readyState: number;
};

export type EventSocketOptions = {
  url: string;
  open?: (url: string) => SocketLike;
  /** Waits before reconnect attempt `n`: doubling from 250 ms to 10 s. */
  backoff?: (attempt: number) => number;
  /** How long to gather messages into one batch, so streaming stays cheap. */
  batchMs?: number;
};

export const defaultBackoff = (attempt: number) => Math.min(250 * 2 ** attempt, 10_000);

export function isSessionEvent(message: SocketMessage): message is SessionEnvelope {
  return "seq" in message;
}

/**
 * One reconnecting socket to the host. It re-sends subscriptions after a
 * reconnect, holds messages sent while closed, and hands listeners batches.
 */
export class EventSocket {
  private socket: SocketLike | null = null;
  private attempt = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private flushTimer: ReturnType<typeof setTimeout> | undefined;
  private pending: SocketMessage[] = [];
  private reconnectedPending = false;
  private everOpen = false;
  private stopped = false;
  private readonly outbox: string[] = [];
  private readonly subscriptions = new Map<string, string>();
  private readonly listeners = new Set<(batch: Batch) => void>();
  private readonly statusListeners = new Set<(status: LinkStatus) => void>();
  status: LinkStatus = "connecting";

  constructor(private readonly options: EventSocketOptions) {}

  start(): void {
    this.stopped = false;
    this.connect();
  }

  stop(): void {
    this.stopped = true;
    clearTimeout(this.timer);
    clearTimeout(this.flushTimer);
    this.socket?.close();
    this.socket = null;
  }

  onBatch(listener: (batch: Batch) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  onStatus(listener: (status: LinkStatus) => void): () => void {
    this.statusListeners.add(listener);
    return () => this.statusListeners.delete(listener);
  }

  send(message: ClientMessage): void {
    const data = JSON.stringify(message);
    if (this.socket && this.socket.readyState === 1) this.socket.send(data);
    else this.outbox.push(data);
  }

  /** Sends `message` now and again after every reconnect, until unsubscribed. */
  subscribe(key: string, message: ClientMessage): void {
    const data = JSON.stringify(message);
    this.subscriptions.set(key, data);
    if (this.socket && this.socket.readyState === 1) this.socket.send(data);
  }

  unsubscribe(key: string): void {
    this.subscriptions.delete(key);
  }

  private setStatus(status: LinkStatus): void {
    if (this.status === status) return;
    this.status = status;
    for (const listener of this.statusListeners) listener(status);
  }

  private connect(): void {
    if (this.stopped) return;
    const open =
      this.options.open ?? ((url: string) => new WebSocket(url) as unknown as SocketLike);
    const socket = open(this.options.url);
    this.socket = socket;
    socket.onopen = () => {
      this.attempt = 0;
      if (this.everOpen) this.reconnectedPending = true;
      this.everOpen = true;
      for (const data of this.subscriptions.values()) socket.send(data);
      for (const data of this.outbox.splice(0)) socket.send(data);
      this.setStatus("online");
      if (this.reconnectedPending) this.schedule();
    };
    socket.onmessage = (event) => {
      try {
        this.pending.push(JSON.parse(String(event.data)) as SocketMessage);
      } catch {
        return; // Not JSON: a newer host's message this build cannot read.
      }
      this.schedule();
    };
    socket.onerror = () => socket.close();
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.setStatus(this.everOpen ? "offline" : "connecting");
      if (this.stopped) return;
      const wait = (this.options.backoff ?? defaultBackoff)(this.attempt++);
      this.timer = setTimeout(() => this.connect(), wait);
    };
  }

  private schedule(): void {
    if (this.flushTimer !== undefined) return;
    this.flushTimer = setTimeout(() => this.flush(), this.options.batchMs ?? 16);
  }

  private flush(): void {
    this.flushTimer = undefined;
    const batch: Batch = { messages: this.pending.splice(0), reconnected: this.reconnectedPending };
    this.reconnectedPending = false;
    if (batch.messages.length === 0 && !batch.reconnected) return;
    for (const listener of this.listeners) listener(batch);
  }
}
