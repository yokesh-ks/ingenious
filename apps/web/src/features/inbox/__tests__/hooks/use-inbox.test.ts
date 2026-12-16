import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { InboxEvent } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { createFakeSocket, FakeSocket } from "@/test/fake-socket";
import { useInbox } from "../../hooks/use-inbox";

const event = (over: Partial<InboxEvent> = {}): InboxEvent => ({
  id: "e1",
  kind: "approval_requested",
  title: "Fix it",
  link: "/chats/c1",
  session_id: "c1",
  call_id: "t1",
  read: false,
  created_at: 1,
  ...over,
});

describe("useInbox", () => {
  beforeEach(() => FakeSocket.reset());
  afterEach(() => vi.unstubAllGlobals());

  it("loads the events and counts the unread ones", async () => {
    fakeFetch({ "GET /api/inbox": [event(), event({ id: "e2", read: true })] });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.events).toHaveLength(2));
    expect(result.current.unread).toBe(1);
  });

  it("puts a new event on top as it arrives", async () => {
    fakeFetch({ "GET /api/inbox": [event()] });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.events).toHaveLength(1));
    const fresh = event({ id: "e2", kind: "run_finished", call_id: null });
    act(() => FakeSocket.latest().emitRaw(JSON.stringify({ type: "inbox_event", event: fresh })));
    expect(result.current.events.map((e) => e.id)).toEqual(["e2", "e1"]);
    expect(result.current.unread).toBe(2);
  });

  it("answers an approval card over the socket and marks the event read", async () => {
    const fetch = fakeFetch({
      "GET /api/inbox": [event()],
      "POST /api/inbox/e1/read": { status: 204, body: null },
    });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.events).toHaveLength(1));
    act(() => FakeSocket.latest().open());

    let sent = false;
    act(() => {
      sent = result.current.answer(result.current.events[0] as InboxEvent, "approve");
    });
    expect(sent).toBe(true);
    expect(JSON.parse(FakeSocket.latest().sent[0] as string)).toEqual({
      type: "answer_approval",
      session_id: "c1",
      call_id: "t1",
      decision: "approve",
    });
    expect(result.current.unread).toBe(0);
    await waitFor(() =>
      expect(fetch).toHaveBeenCalledWith("/api/inbox/e1/read", { method: "POST" }),
    );
  });

  it("does not answer while the socket is closed", async () => {
    fakeFetch({ "GET /api/inbox": [event()] });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.events).toHaveLength(1));
    expect(result.current.answer(result.current.events[0] as InboxEvent, "deny")).toBe(false);
    expect(FakeSocket.latest().sent).toEqual([]);
  });

  it("reloads once a card is answered elsewhere", async () => {
    let calls = 0;
    fakeFetch({
      "GET /api/inbox": () => {
        calls += 1;
        return { body: [event({ read: calls > 1 })] };
      },
    });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.unread).toBe(1));
    act(() =>
      FakeSocket.latest().emitRaw(
        JSON.stringify({ type: "approval_resolved", session_id: "c1", call_id: "t1" }),
      ),
    );
    await waitFor(() => expect(result.current.unread).toBe(0));
  });

  it("marks every event read", async () => {
    fakeFetch({
      "GET /api/inbox": [event(), event({ id: "e2" })],
      "POST /api/inbox/read-all": { status: 204, body: null },
    });
    const { result } = renderHook(() => useInbox({ createSocket: createFakeSocket }));
    await waitFor(() => expect(result.current.unread).toBe(2));
    await act(() => result.current.markAllRead());
    expect(result.current.unread).toBe(0);
  });
});
