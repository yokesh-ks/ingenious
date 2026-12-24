import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, render } from "@testing-library/react";
import { rmSync } from "node:fs";
import path from "node:path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { emptySession, type SessionState, sessionReducer } from "@/features/session/reducer";
import { ev } from "@/features/session/test-events";
import { Transcript } from "@/features/session/transcript/transcript";
import type { LiveSession } from "@/features/session/use-live-session";
import { OutputBatcher } from "@/features/terminal/terminal-view";
import { workspaceKey } from "@/features/workspace/api";
import { FileTree, flatten } from "@/features/workspace/tree";
import { HostProvider } from "@/host";
import type { DirectoryListing, SessionEnvelope } from "@/protocol";
import { fakeHost } from "@/test/fake-host";
import { LIMITS } from "./limits";
import { record, time } from "./measure";

const TRANSCRIPT_ITEMS = 10_000;
const TREE_ROWS = 20_000;
const TERMINAL_LINES = 10_000;

beforeAll(() => {
  rmSync(path.resolve(import.meta.dirname, "results/latest.tsv"), { force: true });
  // jsdom has no layout; the virtual lists read the scroller's size.
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1000);
});
afterEach(() => document.body.replaceChildren());

/** A turn of user messages, replies and finished tool calls, `count` items long. */
function transcriptEvents(count: number): SessionEnvelope[] {
  const events: SessionEnvelope[] = [ev(1, { type: "turn_started", turn: 1 })];
  let seq = 2;
  for (let i = 0; i < count; i++) {
    if (i % 3 === 0) events.push(ev(seq++, { type: "user_message", text: `Question ${i}` }));
    else if (i % 3 === 1) events.push(ev(seq++, { type: "output", chunk: `Answer ${i}.` }));
    else
      events.push(
        ev(seq++, {
          type: "tool_call",
          call_id: `c${i}`,
          name: "read",
          args: { path: `src/f${i}.ts` },
        }),
        ev(seq++, { type: "tool_result", call_id: `c${i}`, is_error: false, output: "done" }),
      );
  }
  return events;
}

const none = () => undefined;

function liveSession(state: SessionState): LiveSession {
  return {
    sessionId: "s1",
    state,
    events: [],
    loaded: true,
    hasOlder: false,
    loadingOlder: false,
    loadOlder: none,
    send: none,
    answerApproval: none,
    answerQuestion: none,
    stop: none,
  } as unknown as LiveSession;
}

/** The transcript with the host and query cache its row actions read. */
function TranscriptView({ state }: { state: SessionState }) {
  return (
    <HostProvider client={fakeHost().client()}>
      <Transcript session={liveSession(state)} readOnly />
    </HostProvider>
  );
}

const drawnRows = (container: HTMLElement) => container.querySelectorAll("[data-index]").length;

describe("transcript of 10,000 items", () => {
  let state = emptySession;

  it("folds the events within the limit", async () => {
    const events = transcriptEvents(TRANSCRIPT_ITEMS);
    const ms = await time(() => {
      state = sessionReducer(emptySession, { kind: "events", events });
    });
    record("transcript: fold events", ms, LIMITS.transcriptReduce);
    expect(state.items.length).toBeGreaterThanOrEqual(TRANSCRIPT_ITEMS);
    expect(ms).toBeLessThan(LIMITS.transcriptReduce);
  });

  it("draws only the rows in view, and a streamed item quickly", async () => {
    let view: ReturnType<typeof render> | undefined;
    const first = await time(() => {
      view?.unmount();
      view = render(<TranscriptView state={state} />);
    });
    const container = view?.container as HTMLElement;
    record("transcript: first draw", first, LIMITS.transcriptFirstDraw);
    record("transcript: rows in the page", drawnRows(container), LIMITS.drawnRows, "rows");
    expect(first).toBeLessThan(LIMITS.transcriptFirstDraw);
    expect(drawnRows(container)).toBeLessThanOrEqual(LIMITS.drawnRows);

    let seq = 1_000_000;
    const append = await time(() =>
      act(() => {
        state = sessionReducer(state, {
          kind: "events",
          events: [ev(seq++, { type: "user_message", text: "More" })],
        });
        view?.rerender(<TranscriptView state={state} />);
      }),
    );
    record("transcript: one streamed item", append, LIMITS.transcriptAppend);
    expect(append).toBeLessThan(LIMITS.transcriptAppend);
  });
});

describe("file tree of 20,000 rows", () => {
  const listing: DirectoryListing = {
    path: "",
    entries: Array.from({ length: TREE_ROWS }, (_, i) => ({
      name: `file-${i}.ts`,
      kind: "file",
      size: 1,
    })),
    truncated: false,
  } as unknown as DirectoryListing;

  it("builds the rows within the limit", async () => {
    let rows: ReturnType<typeof flatten> = [];
    const ms = await time(() => {
      rows = flatten(new Map([["", listing]]), new Set());
    });
    record("file tree: build rows", ms, LIMITS.treeFlatten);
    expect(rows).toHaveLength(TREE_ROWS);
    expect(ms).toBeLessThan(LIMITS.treeFlatten);
  });

  it("draws only the rows in view", async () => {
    const { client } = fakeHost();
    let view: ReturnType<typeof render> | undefined;
    const ms = await time(async () => {
      view?.unmount();
      const queries = new QueryClient();
      queries.setQueryData(workspaceKey("/api/projects/p1", "directory", ""), listing);
      view = render(
        <HostProvider client={client()}>
          <QueryClientProvider client={queries}>
            <FileTree base="/api/projects/p1" selected={null} onOpen={() => undefined} />
          </QueryClientProvider>
        </HostProvider>,
      );
      await view.findByRole("button", { name: "file-0.ts" });
    });
    const container = view?.container as HTMLElement;
    record("file tree: first draw", ms, LIMITS.treeFirstDraw);
    record("file tree: rows in the page", drawnRows(container), LIMITS.drawnRows, "rows");
    expect(ms).toBeLessThan(LIMITS.treeFirstDraw);
    expect(drawnRows(container)).toBeLessThanOrEqual(LIMITS.drawnRows);
  });
});

describe("terminal flood of 10,000 lines", () => {
  it("writes once a frame and keeps up", async () => {
    const line = new TextEncoder().encode(`${"x".repeat(78)}\r\n`);
    let frames = 0;
    let bytes = 0;
    let pending: (() => void) | null = null;
    const batcher = new OutputBatcher(
      (data) => {
        bytes += data.length;
      },
      (flush) => {
        pending = flush;
      },
    );
    const ms = await time(() => {
      // Output arrives in 100-line chunks, and a frame passes after each ten.
      for (let i = 0; i < TERMINAL_LINES; i++) {
        batcher.push(line);
        if (i % 1000 === 999 && pending) {
          const flush: () => void = pending;
          pending = null;
          frames += 1;
          flush();
        }
      }
    }, 1);
    record("terminal: 10,000 lines", ms, LIMITS.terminalFlood);
    record(
      "terminal: writes per frame",
      batcher.writes / frames,
      LIMITS.terminalWritesPerFrame,
      "writes",
    );
    expect(bytes).toBe(line.length * TERMINAL_LINES);
    expect(batcher.writes).toBe(frames);
    expect(ms).toBeLessThan(LIMITS.terminalFlood);
  });
});
