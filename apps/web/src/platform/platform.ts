// Machine features behind one interface (PRD §5.1): views ask the platform,
// never a browser or desktop API, so the desktop and web apps share views.

/** A feature this machine cannot offer, with the reason shown to the user. */
export type Unavailable = { available: false; reason: UnavailableReason };
export type UnavailableReason = "not-on-web" | "not-allowed" | "not-supported";
export type Answer<T> = { available: true; value: T } | Unavailable;

export type Notice = { title: string; body?: string; tag?: string };
export type WindowState = {
  width: number;
  height: number;
  x: number;
  y: number;
  maximized: boolean;
};

export interface Platform {
  /** "web" or "desktop": for labels only; views never branch on it. */
  readonly kind: "web" | "desktop";
  /** Lets the user pick a folder on this machine. */
  pickFolder(): Promise<Answer<string | null>>;
  /** Shows a system notification; clicking it calls `onClick`. */
  notify(notice: Notice, onClick?: () => void): Promise<Answer<void>>;
  copyText(text: string): Promise<Answer<void>>;
  /** Opens a web page or mail address outside the app. */
  openExternal(url: string): Answer<void>;
  /** Links such as ingenious://pair?code=… that open the app. */
  onDeepLink(listener: (url: string) => void): () => void;
  /** Shows the highest usage meter on the tray or menu bar icon. */
  setTrayGauge(ratio: number | null, tooltip: string): Answer<void>;
  /** Starts the app when the user signs in. */
  setStartAtLogin(on: boolean): Promise<Answer<void>>;
  /** Restores and remembers the window's size and place. */
  windowState(): Answer<WindowState | null>;
}

export const unavailable = (reason: UnavailableReason): Unavailable => ({
  available: false,
  reason,
});
export const ok = <T>(value: T): Answer<T> => ({ available: true, value });
