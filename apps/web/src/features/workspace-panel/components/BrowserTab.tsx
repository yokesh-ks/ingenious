import { AppWindowIcon, LoaderCircleIcon } from "lucide-react";
import { type BrowserFrame, useBrowserView } from "../hooks/use-browser-view";
import { PaneHeader } from "./pane-parts";

/** The frame as an image address. */
export const frameSrc = (frame: BrowserFrame) => `data:image/jpeg;base64,${frame.data}`;

/**
 * The Browser tab: the agent's headless browser, streamed live while the
 * tab shows (PRD §6.2 Workspace panel). The address bar shows the page's
 * address and cannot be edited; closing the tab stops only the stream.
 */
export default function BrowserTab({
  sessionId,
  watching,
  using,
  createSocket,
}: {
  sessionId: string;
  /** Whether the tab is on screen: the page streams only then. */
  watching: boolean;
  /** Whether a browser tool call is running. */
  using: boolean;
  createSocket?: (url: string) => WebSocket;
}) {
  const { frame } = useBrowserView(sessionId, watching, { createSocket });

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-[1_1_auto] flex-col">
      <PaneHeader>
        <AppWindowIcon aria-hidden className="size-3.5 flex-none text-muted-foreground" />
        <input
          aria-label="Address"
          readOnly
          value={frame?.url ?? ""}
          placeholder="No page open"
          className="mr-2 h-7 min-w-0 flex-1 truncate rounded border-[0.5px] border-border bg-muted/40 px-2 text-xs text-foreground outline-none"
        />
        {using && (
          <span className="flex flex-none items-center gap-1.5 pr-1 text-xs text-muted-foreground">
            <LoaderCircleIcon aria-hidden className="size-3.5 animate-spin" />
            Agent is using the browser
          </span>
        )}
      </PaneHeader>
      {frame ? (
        <div className="flex min-h-0 flex-1 items-start justify-center overflow-auto bg-muted/30">
          <img
            src={frameSrc(frame)}
            alt={`The agent's browser showing ${frame.url || "a page"}`}
            draggable={false}
            className="max-w-full select-none"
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
              ? "The agent is using the browser. Its page shows here."
              : "The agent's browser shows here when it opens a page."}
          </p>
        </div>
      )}
    </div>
  );
}
