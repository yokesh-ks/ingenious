import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { InboxEvent } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { badge, filterEvents, groupOf, upsert } from "./inbox";

const item = (fields: Partial<InboxEvent> = {}): InboxEvent => ({
  id: "e1",
  kind: "run_finished",
  title: "Nightly report finished",
  link: "/scheduled",
  session_id: null,
  call_id: null,
  read: false,
  created_at: Date.now() - 60_000,
  ...fields,
});

const approval = item({
  id: "e2",
  kind: "approval_requested",
  title: "Run npm test?",
  link: "/chats/s1",
  session_id: "s1",
  call_id: "c1",
});

describe("inbox model", () => {
  it("groups, filters, replaces and counts", () => {
    expect(groupOf("agent_question")).toBe("attention");
    expect(groupOf("scan_completed")).toBe("reviews");
    const events = [item(), approval, item({ id: "e3", read: true, kind: "usage_alert" })];
    expect(filterEvents(events, "attention", false).map((e) => e.id)).toEqual(["e2"]);
    expect(filterEvents(events, "all", true).map((e) => e.id)).toEqual(["e1", "e2"]);
    expect(upsert(events, item({ title: "again" })).map((e) => e.title)[0]).toBe("again");
    expect(upsert(events, item()).length).toBe(3);
    expect(badge(120)).toBe("99+");
  });
});

async function socket() {
  await waitFor(() => expect(FakeSocket.all.length).toBeGreaterThan(0));
  const latest = FakeSocket.latest();
  act(() => latest.accept());
  return latest;
}

describe("activity inbox", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("counts unread events, takes new ones live and filters them", async () => {
    renderApp("/playbooks", { "GET /api/inbox": () => [item()] });
    expect(
      await screen.findByRole("button", { name: "Activity inbox, 1 unread" }),
    ).toBeInTheDocument();
    const live = await socket();
    act(() => live.receive({ type: "inbox_event", event: approval }));
    const bell = await screen.findByRole("button", { name: "Activity inbox, 2 unread" });
    await userEvent.click(bell);
    const list = await screen.findByRole("list", { name: "Activity" });
    expect(within(list).getByText("Run npm test?")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: "Needs you" }));
    expect(within(list).queryByText("Nightly report finished")).not.toBeInTheDocument();
  });

  it("approves from the inbox and marks events read", async () => {
    const { host } = renderApp("/playbooks", {
      "GET /api/inbox": () => [item(), approval],
      "POST /api/inbox/e1/read": () => undefined,
      "POST /api/inbox/read-all": () => undefined,
    });
    const live = await socket();
    await userEvent.click(await screen.findByRole("button", { name: "Activity inbox, 2 unread" }));
    await userEvent.click(await screen.findByRole("button", { name: "Approve" }));
    expect(live.sent.map((s) => JSON.parse(s))).toContainEqual({
      type: "answer_approval",
      session_id: "s1",
      call_id: "c1",
      decision: "approve",
    });
    await userEvent.click(screen.getByRole("button", { name: "Mark read" }));
    await waitFor(() => expect(host.calls.some((c) => c.path === "/api/inbox/e1/read")).toBe(true));
    expect(screen.getByRole("button", { name: "Activity inbox" })).toBeInTheDocument();
  });

  it("opens an event's link", async () => {
    const { router } = renderApp("/playbooks", {
      "GET /api/inbox": () => [item({ read: true })],
    });
    await userEvent.click(await screen.findByRole("button", { name: "Activity inbox" }));
    await userEvent.click(await screen.findByRole("button", { name: /Nightly report finished/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/scheduled"));
  });

  it("notifies only while the window is in the background", async () => {
    const { platform } = renderApp("/playbooks", { "GET /api/inbox": () => [] });
    const live = await socket();
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    act(() => live.receive({ type: "inbox_event", event: approval }));
    await screen.findByRole("button", { name: "Activity inbox, 1 unread" });
    expect(platform.calls.filter((c) => c[0] === "notify")).toHaveLength(0);
    focused.mockReturnValue(false);
    act(() =>
      live.receive({
        type: "inbox_event",
        event: item({ id: "e9", kind: "agent_question", title: "Which branch?" }),
      }),
    );
    await waitFor(() =>
      expect(platform.calls).toContainEqual([
        "notify",
        { title: "Question", body: "Which branch?", tag: "e9" },
      ]),
    );
    act(() => live.receive({ type: "inbox_event", event: item({ id: "e10" }) }));
    expect(platform.calls.filter((c) => c[0] === "notify")).toHaveLength(1);
    focused.mockRestore();
  });
});
