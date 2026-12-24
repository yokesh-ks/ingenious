import "@xterm/xterm/css/xterm.css";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";
import { useHost } from "@/host";
import { t } from "@/i18n";
import { useTheme } from "@/lib/theme";
import { usePlatform } from "@/platform";
import type { TerminalInput } from "@/protocol";

/** Lines kept above the screen. */
export const SCROLLBACK = 10_000;

/** What a terminal needs of a socket; a browser WebSocket fits, and tests pass their own. */
export type TerminalSocket = {
  binaryType: string;
  readyState: number;
  onopen: ((event: Event) => void) | null;
  onclose: ((event: CloseEvent) => void) | null;
  onmessage: ((event: MessageEvent) => void) | null;
  send(data: string): void;
  close(): void;
};

export type Link = "connecting" | "open" | "exited" | "lost";

// oxlint-disable-next-line no-restricted-globals -- a PTY socket is opened from an effect, not in render
const openSocket = (url: string): TerminalSocket => new WebSocket(url);

/** The terminal's colours, read from the theme's tokens. */
function themeColours() {
  const style = getComputedStyle(document.documentElement);
  const read = (name: string) => style.getPropertyValue(name).trim() || undefined;
  return {
    background: read("--color-surface-sunken"),
    foreground: read("--color-ink"),
    cursor: read("--color-ink"),
    selectionBackground: read("--color-cobalt-wash"),
  };
}

/**
 * Output gathered between animation frames and written to the terminal once
 * per frame, so a flood of output draws a few times a second, not per chunk.
 */
export class OutputBatcher {
  private pending: Uint8Array[] = [];
  private scheduled = false;
  writes = 0;

  constructor(
    private readonly write: (data: Uint8Array) => void,
    private readonly schedule: (flush: () => void) => void = (flush) =>
      requestAnimationFrame(flush),
  ) {}

  push(chunk: Uint8Array): void {
    this.pending.push(chunk);
    if (this.scheduled) return;
    this.scheduled = true;
    this.schedule(() => this.flush());
  }

  flush(): void {
    this.scheduled = false;
    if (this.pending.length === 0) return;
    const size = this.pending.reduce((n, c) => n + c.length, 0);
    const all = new Uint8Array(size);
    let at = 0;
    for (const chunk of this.pending) {
      all.set(chunk, at);
      at += chunk.length;
    }
    this.pending = [];
    this.writes += 1;
    this.write(all);
  }
}

/**
 * One host terminal (a PTY) drawn by xterm.js: output arrives as bytes on
 * the terminal's socket, keys and pastes go back as input, and the size
 * follows the panel. Ctrl+Shift+C copies the selection.
 */
export function TerminalView({
  base,
  tab,
  active,
  connect = openSocket,
}: {
  base: string;
  tab: string;
  active: boolean;
  connect?: (url: string) => TerminalSocket;
}) {
  const host = useHost();
  const platform = usePlatform();
  const { theme } = useTheme();
  const box = useRef<HTMLDivElement>(null);
  const term = useRef<Terminal | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const [link, setLink] = useState<Link>("connecting");

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const terminal = new Terminal({
      scrollback: SCROLLBACK,
      fontFamily: '"IBM Plex Mono", ui-monospace, monospace',
      fontSize: 13,
      cursorBlink: true,
      theme: themeColours(),
    });
    const fitter = new FitAddon();
    terminal.loadAddon(fitter);
    terminal.open(element);
    term.current = terminal;
    fit.current = fitter;

    const socket = connect(host.socketUrl(`${base}/terminal?tab=${encodeURIComponent(tab)}`));
    socket.binaryType = "arraybuffer";
    const send = (input: TerminalInput) => {
      if (socket.readyState === 1) socket.send(JSON.stringify(input));
    };
    const batcher = new OutputBatcher((data) => terminal.write(data));
    socket.onopen = () => {
      setLink("open");
      try {
        fitter.fit();
      } catch {
        // A hidden panel has no size yet; the resize below sends it later.
      }
      send({ type: "resize", cols: terminal.cols, rows: terminal.rows });
    };
    socket.onmessage = (event) => {
      if (typeof event.data === "string") {
        try {
          if ((JSON.parse(event.data) as { type?: string }).type === "exit") setLink("exited");
        } catch {
          // Only the exit notice comes as text.
        }
        return;
      }
      batcher.push(new Uint8Array(event.data as ArrayBuffer));
    };
    socket.onclose = () => setLink((now) => (now === "exited" ? now : "lost"));
    const typed = terminal.onData((data) => send({ type: "input", data }));
    const resized = terminal.onResize(({ cols, rows }) => send({ type: "resize", cols, rows }));
    terminal.attachCustomKeyEventHandler((event) => {
      if (
        event.type === "keydown" &&
        event.ctrlKey &&
        event.shiftKey &&
        event.key.toLowerCase() === "c"
      ) {
        const selection = terminal.getSelection();
        if (selection) void platform.copyText(selection);
        return false;
      }
      return true;
    });
    const observer = new ResizeObserver(() => {
      try {
        fitter.fit();
      } catch {
        // No size while hidden.
      }
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      typed.dispose();
      resized.dispose();
      socket.onclose = null;
      socket.close();
      terminal.dispose();
      term.current = null;
    };
  }, [base, tab, host, connect, platform]);

  // The colours follow the theme: its tokens are read again whenever it changes.
  useEffect(() => {
    if (term.current && theme) term.current.options.theme = themeColours();
  }, [theme]);

  useEffect(() => {
    if (!active) return;
    try {
      fit.current?.fit();
    } catch {
      // Not drawn yet.
    }
    term.current?.focus();
  }, [active]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {link !== "open" && (
        <p role="status" className="border-b border-line px-3 py-1 text-xs text-ink-muted">
          {link === "connecting"
            ? t("web.terminal.connecting")
            : link === "exited"
              ? t("web.terminal.exited")
              : t("web.terminal.lost")}
        </p>
      )}
      <div
        ref={box}
        className="min-h-0 flex-1 bg-surface-sunken p-1"
        data-testid={`terminal-${tab}`}
      />
    </div>
  );
}
