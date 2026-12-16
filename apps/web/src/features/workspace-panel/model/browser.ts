import type { SessionEnvelope } from "@/api/types";

/** Whether `name` is one of the agent's browser tools. */
export const isBrowserTool = (name: string) => name.startsWith("browser_");

/** What the agent's browser is doing, from a session's events. */
export interface BrowserActivity {
  /** A browser tool call is running. */
  using: boolean;
  /** The user holds the browser: its tools wait for them to hand it back. */
  controlled: boolean;
}

/** Folds a session's events into what its browser is doing now. */
export function browserActivity(events: SessionEnvelope[]): BrowserActivity {
  const running = new Set<string>();
  let controlled = false;
  for (const event of events) {
    if (event.type === "tool_call" && isBrowserTool(event.name)) running.add(event.call_id);
    else if (event.type === "tool_result") running.delete(event.call_id);
    else if (event.type === "turn_ended") running.clear();
    else if (event.type === "browser_control_taken") controlled = true;
    else if (event.type === "browser_control_returned") controlled = false;
  }
  return { using: running.size > 0, controlled };
}

/** The size of a frame in its own pixels. */
export interface FrameSize {
  width: number;
  height: number;
}

/** Where a pointer at (`clientX`, `clientY`) falls on a frame drawn in
 * `rect`, in the frame's own pixels, kept inside the frame. */
export function framePoint(
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
  size: FrameSize,
): { x: number; y: number } {
  const scale = (offset: number, shown: number, full: number) =>
    shown > 0 ? Math.min(full, Math.max(0, Math.round((offset * full) / shown))) : 0;
  return {
    x: scale(clientX - rect.left, rect.width, size.width),
    y: scale(clientY - rect.top, rect.height, size.height),
  };
}

/** The modifier keys held, as the DevTools Protocol counts them. */
export function modifierBits(event: {
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}): number {
  return (
    (event.altKey ? 1 : 0) |
    (event.ctrlKey ? 2 : 0) |
    (event.metaKey ? 4 : 0) |
    (event.shiftKey ? 8 : 0)
  );
}

/** The text a key types: a printable character, or a new line for Enter. */
export function keyText(key: string): string | undefined {
  if (key === "Enter") return "\r";
  return [...key].length === 1 ? key : undefined;
}
