import { Hand, MousePointerClick } from "lucide-react";
import {
  type KeyboardEvent,
  type MouseEvent,
  type WheelEvent,
  useEffect,
  useRef,
  useState,
} from "react";
import { Button } from "@/components/ui/button";
import { useLive } from "@/host";
import { t } from "@/i18n";
import type { BrowserInput, KeyEventKind, MouseButton, MouseEventKind } from "@/protocol";

type Frame = { url: string; data: string; width: number; height: number };

/** The size a JPEG says it is, read from its start; null when it says none. */
export function jpegSize(base64: string): { width: number; height: number } | null {
  let bytes: Uint8Array;
  try {
    bytes = Uint8Array.from(atob(base64.slice(0, 4096 - (4096 % 4))), (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
  let i = 2;
  while (i + 9 < bytes.length) {
    if (bytes[i] !== 0xff) return null;
    const marker = bytes[i + 1] ?? 0;
    const length = ((bytes[i + 2] ?? 0) << 8) | (bytes[i + 3] ?? 0);
    if (marker >= 0xc0 && marker <= 0xc3) {
      return {
        height: ((bytes[i + 5] ?? 0) << 8) | (bytes[i + 6] ?? 0),
        width: ((bytes[i + 7] ?? 0) << 8) | (bytes[i + 8] ?? 0),
      };
    }
    i += 2 + length;
  }
  return null;
}

const scale = (offset: number, shown: number, whole: number) =>
  shown <= 0 ? 0 : Math.min(whole, Math.max(0, Math.round((offset * whole) / shown)));

/** A point on the drawn frame, in the page's own pixels. */
export function framePoint(
  x: number,
  y: number,
  drawn: { width: number; height: number },
  full: { width: number; height: number },
) {
  return { x: scale(x, drawn.width, full.width), y: scale(y, drawn.height, full.height) };
}

/** The modifier keys held, as the DevTools Protocol counts them. */
export function modifierBits(e: {
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}): number {
  return (
    Number(e.altKey) |
    (Number(e.ctrlKey) << 1) |
    (Number(e.metaKey) << 2) |
    (Number(e.shiftKey) << 3)
  );
}

/** The text a key types: a printable character, or a new line for Enter. */
export function keyText(key: string): string | undefined {
  if (key === "Enter") return "\r";
  return [...key].length === 1 ? key : undefined;
}

const KEY_CODES: Record<string, number> = {
  Backspace: 8,
  Tab: 9,
  Enter: 13,
  Shift: 16,
  Control: 17,
  Alt: 18,
  Escape: 27,
  " ": 32,
  PageUp: 33,
  PageDown: 34,
  End: 35,
  Home: 36,
  ArrowLeft: 37,
  ArrowUp: 38,
  ArrowRight: 39,
  ArrowDown: 40,
  Delete: 46,
};

/** The Windows virtual key code of `key`, which some pages still read. */
export function keyCode(key: string): number {
  if (key in KEY_CODES) return KEY_CODES[key] ?? 0;
  return /^[a-z0-9]$/i.test(key) ? key.toUpperCase().charCodeAt(0) : 0;
}

const BUTTONS: MouseButton[] = ["left", "middle", "right"];

/**
 * The agent's headless browser, streamed while this view shows. Take control
 * pauses the agent's browser tools and sends clicks and keys to the page
 * until you hand it back.
 */
export function BrowserView({
  sessionId,
  controlled,
  using,
}: {
  sessionId: string;
  controlled: boolean;
  using: boolean;
}) {
  const live = useLive();
  const [frame, setFrame] = useState<Frame | null>(null);
  const image = useRef<HTMLImageElement>(null);
  const surface = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const key = `browser:${sessionId}`;
    live.subscribe(key, { type: "browser_attach", session_id: sessionId });
    const stop = live.onBatch(({ messages }) => {
      for (const message of messages) {
        if (message.type === "browser_frame" && message.session_id === sessionId) {
          const size = jpegSize(message.data) ?? { width: 1280, height: 800 };
          setFrame({ url: message.url, data: message.data, ...size });
        }
      }
    });
    return () => {
      stop();
      live.unsubscribe(key);
      live.send({ type: "browser_detach", session_id: sessionId });
    };
  }, [live, sessionId]);

  useEffect(() => {
    if (controlled) surface.current?.focus();
  }, [controlled]);

  const input = (value: BrowserInput) =>
    live.send({ type: "browser_input", session_id: sessionId, input: value });
  const mouse = (
    event: MouseEventKind,
    e: MouseEvent<HTMLDivElement> | WheelEvent<HTMLDivElement>,
    clicks = 0,
  ) => {
    if (!controlled || !frame || !image.current) return;
    const rect = image.current.getBoundingClientRect();
    const point = framePoint(e.clientX - rect.left, e.clientY - rect.top, rect, frame);
    input({
      kind: "mouse",
      event,
      ...point,
      width: frame.width,
      height: frame.height,
      button: event === "move" || event === "wheel" ? "none" : (BUTTONS[e.button] ?? "left"),
      click_count: clicks,
      delta_x: "deltaX" in e ? Math.round(e.deltaX) : 0,
      delta_y: "deltaY" in e ? Math.round(e.deltaY) : 0,
      modifiers: modifierBits(e),
    });
  };
  const key = (event: KeyEventKind, e: KeyboardEvent<HTMLDivElement>) => {
    if (!controlled) return;
    e.preventDefault();
    const text = event === "down" ? keyText(e.key) : undefined;
    input({
      kind: "key",
      event,
      key: e.key,
      code: e.code,
      key_code: keyCode(e.key),
      modifiers: modifierBits(e),
      ...(text ? { text } : {}),
    });
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-2 border-b border-line px-2 py-1.5">
        <input
          readOnly
          value={frame?.url ?? ""}
          placeholder={t("workspacePanel.browserTab.noPageOpen")}
          aria-label={t("workspacePanel.browserTab.address")}
          className="h-7 min-w-0 flex-1 rounded-md bg-surface-sunken px-2 font-mono text-xs"
        />
        {controlled ? (
          <Button
            size="sm"
            className="h-7 gap-1.5"
            onClick={() =>
              live.send({ type: "browser_control", session_id: sessionId, action: "hand_back" })
            }
          >
            <Hand aria-hidden className="size-3.5" />
            {t("workspacePanel.browserTab.handBack")}
          </Button>
        ) : (
          <Button
            variant="outline"
            size="sm"
            className="h-7 gap-1.5"
            disabled={!frame}
            onClick={() =>
              live.send({ type: "browser_control", session_id: sessionId, action: "take" })
            }
          >
            <MousePointerClick aria-hidden className="size-3.5" />
            {t("workspacePanel.browserTab.takeControl")}
          </Button>
        )}
      </div>
      <p role="status" className="border-b border-line px-3 py-1 text-xs text-ink-muted">
        {controlled
          ? t("workspacePanel.browserTab.youHaveControlYourClicks")
          : using
            ? t("workspacePanel.browserTab.agentIsUsingTheBrowser")
            : frame
              ? ""
              : t("workspacePanel.browserTab.theAgentSBrowserShows")}
      </p>
      {/* oxlint-disable jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex -- the remote page takes raw clicks and keys while the user holds it */}
      <div
        ref={surface}
        role="application"
        aria-label={t("workspacePanel.browserTab.theAgentSPage")}
        tabIndex={controlled ? 0 : -1}
        onKeyDown={(e) => key("down", e)}
        onKeyUp={(e) => key("up", e)}
        onMouseDown={(e) => mouse("down", e, e.detail)}
        onMouseUp={(e) => mouse("up", e, e.detail)}
        onMouseMove={(e) => mouse("move", e)}
        onWheel={(e) => mouse("wheel", e)}
        onContextMenu={(e) => controlled && e.preventDefault()}
        className={
          controlled
            ? "min-h-0 flex-1 overflow-auto bg-surface-sunken outline-2 outline-cobalt"
            : "min-h-0 flex-1 overflow-auto bg-surface-sunken"
        }
      >
        {frame && (
          <img
            ref={image}
            src={`data:image/jpeg;base64,${frame.data}`}
            alt={t("workspacePanel.browserTab.theAgentSBrowserShowing", {
              value: frame.url || t("workspacePanel.browserTab.aPage"),
            })}
            draggable={false}
            className="w-full select-none"
          />
        )}
      </div>
      {/* oxlint-enable jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex */}
    </div>
  );
}
