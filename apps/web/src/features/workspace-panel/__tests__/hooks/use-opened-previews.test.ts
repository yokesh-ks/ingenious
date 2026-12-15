import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SessionEnvelope } from "@/api/types";
import { useOpenedPreviews } from "../../hooks/use-opened-previews";

const opened = (seq: number, port: number, path = "/"): SessionEnvelope => ({
  seq,
  ts: 0,
  type: "preview_opened",
  session_id: "s1",
  call_id: `p${seq}`,
  port,
  path,
});

const done = (seq: number): SessionEnvelope => ({ seq, ts: 0, type: "done", session_id: "s1" });

describe("useOpenedPreviews", () => {
  it("opens the Preview tab for a preview the agent opens, not for old ones", () => {
    const open = vi.fn();
    const { rerender } = renderHook(
      ({ events, loaded }) => useOpenedPreviews("s1", events, loaded, open),
      { initialProps: { events: [] as SessionEnvelope[], loaded: false } },
    );
    const history = [opened(1, 3000), done(2)];
    rerender({ events: history, loaded: true });
    expect(open).not.toHaveBeenCalled();

    rerender({ events: [...history, opened(3, 5173, "/about")], loaded: true });
    expect(open).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenCalledWith(5173, "/about");

    // The same events again open nothing more.
    rerender({ events: [...history, opened(3, 5173, "/about"), done(4)], loaded: true });
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("starts again for another session", () => {
    const open = vi.fn();
    const { rerender } = renderHook(
      ({ session, events }) => useOpenedPreviews(session, events, true, open),
      { initialProps: { session: "s1", events: [done(1)] } },
    );
    rerender({ session: "s2", events: [opened(1, 3000), opened(2, 4000)] });
    expect(open).not.toHaveBeenCalled();
    rerender({ session: "s2", events: [opened(1, 3000), opened(2, 4000), opened(3, 8000)] });
    expect(open).toHaveBeenCalledWith(8000, "/");
    expect(open).toHaveBeenCalledTimes(1);
  });
});
