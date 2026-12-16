import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SessionEnvelope } from "@/api/types";
import { useOpenedBrowser } from "../../hooks/use-opened-browser";

const call = (seq: number, name: string, session = "s1"): SessionEnvelope => ({
  seq,
  ts: 0,
  type: "tool_call",
  session_id: session,
  call_id: `c${seq}`,
  name,
  args: {},
  turn: 1,
  step: 1,
});

describe("useOpenedBrowser", () => {
  it("opens the Browser tab on the agent's first browser call, not for old ones", () => {
    const open = vi.fn();
    const { rerender } = renderHook(
      ({ events, loaded }) => useOpenedBrowser("s1", events, loaded, open),
      { initialProps: { events: [] as SessionEnvelope[], loaded: false } },
    );
    const history = [call(1, "browser_open")];
    rerender({ events: history, loaded: true });
    expect(open).not.toHaveBeenCalled();

    rerender({ events: [...history, call(2, "bash")], loaded: true });
    expect(open).not.toHaveBeenCalled();
    rerender({ events: [...history, call(2, "bash"), call(3, "browser_open")], loaded: true });
    expect(open).toHaveBeenCalledTimes(1);

    // Later browser calls leave the panel as the user set it.
    rerender({
      events: [...history, call(2, "bash"), call(3, "browser_open"), call(4, "browser_click")],
      loaded: true,
    });
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("starts again for another session", () => {
    const open = vi.fn();
    const { rerender } = renderHook(
      ({ session, events }) => useOpenedBrowser(session, events, true, open),
      { initialProps: { session: "s1", events: [] as SessionEnvelope[] } },
    );
    rerender({ session: "s2", events: [call(1, "browser_open", "s2")] });
    expect(open).not.toHaveBeenCalled();
    rerender({
      session: "s2",
      events: [call(1, "browser_open", "s2"), call(2, "browser_state", "s2")],
    });
    expect(open).toHaveBeenCalledTimes(1);
  });
});
