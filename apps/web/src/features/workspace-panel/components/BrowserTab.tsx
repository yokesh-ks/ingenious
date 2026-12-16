import { AppWindowIcon, HandIcon, LoaderCircleIcon, Undo2Icon } from "lucide-react";
import { type KeyboardEvent, type PointerEvent, useEffect, useRef, type WheelEvent } from "react";
import type { BrowserInput, MouseButton, MouseEventKind } from "@/api/types";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { type BrowserFrame, useBrowserView } from "../hooks/use-browser-view";
import { type FrameSize, framePoint, keyText, modifierBits } from "../model/browser";
import { PaneHeader } from "./pane-parts";

/** The frame as an image address. */
export const frameSrc = (frame: BrowserFrame) => `data:image/jpeg;base64,${frame.data}`;

/** Pointer moves sent at most this often, in milliseconds. */
const MOVE_INTERVAL_MS = 40;

const BUTTONS: MouseButton[] = ["left", "middle", "right"];

/**
 * The Browser tab: the agent's headless browser, streamed live while the
 * tab shows (PRD §6.2 Workspace panel). The address bar shows the page's
 * address and cannot be edited; closing the tab stops only the stream.
 * Take control pauses the agent's browser tools and sends the user's
 * clicks and keys to the page until they hand it back.
 */
export default function BrowserTab({
  sessionId,
  watching,
  using,
  controlled = false,
  createSocket,
}: {
  sessionId: string;
  /** Whether the tab is on screen: the page streams only then. */
  watching: boolean;
  /** Whether a browser tool call is running. */
  using: boolean;
  /** Whether the user holds the browser. */
  controlled?: boolean;
  createSocket?: (url: string) => WebSocket;
}) {
  const { frame, send } = useBrowserView(sessionId, watching, { createSocket });
  const image = useRef<HTMLImageElement>(null);
  const surface = useRef<HTMLDivElement>(null);
  const lastMove = useRef(0);

  // Keys go to the page once the user has control.
  useEffect(() => {
    if (controlled) surface.current?.focus();
  }, [controlled]);

  const control = (action: "take" | "hand_back") =>
    send({ type: "browser_control", session_id: sessionId, action });
  const input = (event: BrowserInput) =>
    send({ type: "browser_input", session_id: sessionId, input: event });

  /** The frame's own size, or the size it is drawn at before it loads. */
  const sizeOf = (img: HTMLImageElement): FrameSize => {
    const rect = img.getBoundingClientRect();
    return {
      width: img.naturalWidth || Math.round(rect.width),
      height: img.naturalHeight || Math.round(rect.height),
    };
  };

  const mouse = (
    kind: MouseEventKind,
    event: PointerEvent<HTMLImageElement> | WheelEvent<HTMLImageElement>,
    extra: Partial<Extract<BrowserInput, { kind: "mouse" }>> = {},
  ) => {
    const img = image.current;
    if (!img) return;
    const size = sizeOf(img);
    const point = framePoint(event.clientX, event.clientY, img.getBoundingClientRect(), size);
    input({
      kind: "mouse",
      event: kind,
      ...point,
      ...size,
      button: "none",
      click_count: 0,
      delta_x: 0,
      delta_y: 0,
      modifiers: modifierBits(event),
      ...extra,
    });
  };

  const pointer = (kind: "down" | "up") => (event: PointerEvent<HTMLImageElement>) => {
    if (!controlled) return;
    event.preventDefault();
    if (kind === "down") {
      surface.current?.focus();
      event.currentTarget.setPointerCapture?.(event.pointerId);
    }
    mouse(kind, event, {
      button: BUTTONS[event.button] ?? "left",
      click_count: Math.max(1, event.detail),
    });
  };

  const move = (event: PointerEvent<HTMLImageElement>) => {
    if (!controlled) return;
    const now = performance.now();
    if (now - lastMove.current < MOVE_INTERVAL_MS) return;
    lastMove.current = now;
    mouse("move", event, { button: event.buttons & 1 ? "left" : "none" });
  };

  const wheel = (event: WheelEvent<HTMLImageElement>) => {
    const img = image.current;
    if (!controlled || !img) return;
    const size = sizeOf(img);
    const rect = img.getBoundingClientRect();
    const ratio = rect.width > 0 ? size.width / rect.width : 1;
    mouse("wheel", event, {
      delta_x: Math.round(event.deltaX * ratio),
      delta_y: Math.round(event.deltaY * ratio),
    });
  };

  const key = (kind: "down" | "up") => (event: KeyboardEvent<HTMLDivElement>) => {
    if (!controlled) return;
    event.preventDefault();
    const text = kind === "down" ? keyText(event.key) : undefined;
    input({
      kind: "key",
      event: kind,
      key: event.key,
      code: event.code,
      ...(text === undefined ? {} : { text }),
      key_code: event.keyCode,
      modifiers: modifierBits(event),
    });
  };

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-[1_1_auto] flex-col">
      <PaneHeader>
        <AppWindowIcon aria-hidden className="size-3.5 flex-none text-muted-foreground" />
        <input
          aria-label={t("workspacePanel.browserTab.address")}
          readOnly
          value={frame?.url ?? ""}
          placeholder={t("workspacePanel.browserTab.noPageOpen")}
          className="mr-2 h-7 min-w-0 flex-1 truncate rounded border-[0.5px] border-border bg-muted/40 px-2 text-xs text-foreground outline-none"
        />
        {using && !controlled && (
          <span className="flex flex-none items-center gap-1.5 pr-1 text-xs text-muted-foreground">
            <LoaderCircleIcon aria-hidden className="size-3.5 animate-spin" />
            {t("workspacePanel.browserTab.agentIsUsingTheBrowser")}
          </span>
        )}
        {controlled ? (
          <Button size="sm" className="h-7 flex-none" onClick={() => control("hand_back")}>
            <Undo2Icon aria-hidden />
            {t("workspacePanel.browserTab.handBack")}
          </Button>
        ) : (
          <Button
            size="sm"
            variant="outline"
            className="h-7 flex-none"
            disabled={!frame}
            onClick={() => control("take")}
          >
            <HandIcon aria-hidden />
            {t("workspacePanel.browserTab.takeControl")}
          </Button>
        )}
      </PaneHeader>
      {controlled && (
        <p className="m-0 flex-none border-b border-border/70 bg-muted/40 px-4 py-1.5 text-xs text-muted-foreground">
          {t("workspacePanel.browserTab.youHaveControlYourClicks")}
        </p>
      )}
      {frame ? (
        <div
          ref={surface}
          role="application"
          aria-label={t("workspacePanel.browserTab.theAgentSPage")}
          tabIndex={controlled ? 0 : -1}
          onKeyDown={key("down")}
          onKeyUp={key("up")}
          className="flex min-h-0 flex-1 items-start justify-center overflow-auto bg-muted/30 outline-none"
        >
          <img
            ref={image}
            src={frameSrc(frame)}
            alt={t("workspacePanel.browserTab.theAgentSBrowserShowing", {
              value: frame.url || t("workspacePanel.browserTab.aPage"),
            })}
            draggable={false}
            onPointerDown={pointer("down")}
            onPointerUp={pointer("up")}
            onPointerMove={move}
            onWheel={wheel}
            onContextMenu={(event) => controlled && event.preventDefault()}
            className={
              controlled ? "max-w-full cursor-default select-none" : "max-w-full select-none"
            }
          />
        </div>
      ) : (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center text-[13px] text-muted-foreground">
          <AppWindowIcon
            aria-hidden
            className="size-8 text-muted-foreground/40"
            strokeWidth={1.25}
          />
          <p className="m-0">
            {using
              ? t("workspacePanel.browserTab.theAgentIsUsingThe")
              : t("workspacePanel.browserTab.theAgentSBrowserShows")}
          </p>
        </div>
      )}
    </div>
  );
}
