import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { InboxEvent } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { createFakeSocket, FakeSocket } from "@/test/fake-socket";
import { InboxBell } from "../../components/InboxBell";

const event = (over: Partial<InboxEvent> = {}): InboxEvent => ({
  id: "e1",
  kind: "approval_requested",
  title: "Fix the login",
  link: "/projects/p1/sessions/s1",
  session_id: "s1",
  call_id: "t1",
  read: false,
  created_at: 1,
  ...over,
});

const events = [
  event(),
  event({ id: "e2", kind: "run_failed", title: "Nightly build", call_id: null }),
  event({ id: "e3", kind: "run_finished", title: "Docs pass", call_id: null, read: true }),
];

describe("InboxBell", () => {
  beforeEach(() => FakeSocket.reset());
  afterEach(() => {
    vi.unstubAllGlobals();
    window.history.replaceState(null, "", "/");
  });

  it("shows the unread count and opens the inbox", async () => {
    fakeFetch({ "GET /api/inbox": events });
    render(<InboxBell createSocket={createFakeSocket} />);
    const bell = await screen.findByRole("button", { name: "Activity inbox, 2 unread" });
    expect(bell).toHaveTextContent("2");
    await userEvent.click(bell);
    expect(screen.getByRole("heading", { name: "Activity" })).toBeInTheDocument();
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
  });

  it("filters by kind and by unread", async () => {
    fakeFetch({ "GET /api/inbox": events });
    render(<InboxBell createSocket={createFakeSocket} />);
    await userEvent.click(await screen.findByRole("button", { name: /Activity inbox/ }));

    await userEvent.click(screen.getByRole("radio", { name: "Runs" }));
    expect(screen.getAllByRole("listitem").map((li) => li.getAttribute("aria-label"))).toEqual([
      "Nightly build",
      "Docs pass",
    ]);
    await userEvent.click(screen.getByRole("switch", { name: "Unread only" }));
    expect(screen.getAllByRole("listitem").map((li) => li.getAttribute("aria-label"))).toEqual([
      "Nightly build",
    ]);
    await userEvent.click(screen.getByRole("radio", { name: "Reviews" }));
    expect(screen.getByText("Nothing here yet.")).toBeInTheDocument();
  });

  it("approves an approval event from the inbox", async () => {
    fakeFetch({
      "GET /api/inbox": events,
      "POST /api/inbox/e1/read": { status: 204, body: null },
    });
    render(<InboxBell createSocket={createFakeSocket} />);
    await userEvent.click(await screen.findByRole("button", { name: /Activity inbox/ }));
    FakeSocket.latest().open();

    const row = screen.getByRole("listitem", { name: "Fix the login" });
    expect(
      within(screen.getByRole("listitem", { name: "Nightly build" })).queryByRole("button", {
        name: "Approve",
      }),
    ).not.toBeInTheDocument();
    await userEvent.click(within(row).getByRole("button", { name: "Approve" }));
    expect(JSON.parse(FakeSocket.latest().sent[0] as string)).toMatchObject({
      type: "answer_approval",
      session_id: "s1",
      call_id: "t1",
      decision: "approve",
    });
    expect(within(row).queryByRole("button", { name: "Approve" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Activity inbox, 1 unread" })).toBeInTheDocument();
  });

  it("denies an approval event", async () => {
    fakeFetch({
      "GET /api/inbox": events,
      "POST /api/inbox/e1/read": { status: 204, body: null },
    });
    render(<InboxBell createSocket={createFakeSocket} />);
    await userEvent.click(await screen.findByRole("button", { name: /Activity inbox/ }));
    FakeSocket.latest().open();
    const row = screen.getByRole("listitem", { name: "Fix the login" });
    await userEvent.click(within(row).getByRole("button", { name: "Deny" }));
    expect(JSON.parse(FakeSocket.latest().sent[0] as string).decision).toBe("deny");
  });

  it("opens an event's session and marks it read", async () => {
    const fetch = fakeFetch({
      "GET /api/inbox": events,
      "POST /api/inbox/e2/read": { status: 204, body: null },
    });
    render(<InboxBell createSocket={createFakeSocket} />);
    await userEvent.click(await screen.findByRole("button", { name: /Activity inbox/ }));
    await userEvent.click(screen.getByRole("button", { name: "Nightly build" }));
    expect(window.location.pathname).toBe("/projects/p1/sessions/s1");
    await waitFor(() =>
      expect(fetch).toHaveBeenCalledWith("/api/inbox/e2/read", { method: "POST" }),
    );
  });

  it("marks everything read", async () => {
    fakeFetch({
      "GET /api/inbox": events,
      "POST /api/inbox/read-all": { status: 204, body: null },
    });
    render(<InboxBell createSocket={createFakeSocket} />);
    await userEvent.click(await screen.findByRole("button", { name: /Activity inbox/ }));
    await userEvent.click(screen.getByRole("button", { name: "Mark all read" }));
    expect(screen.getByRole("button", { name: "Activity inbox" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Mark read" })).not.toBeInTheDocument();
  });
});
