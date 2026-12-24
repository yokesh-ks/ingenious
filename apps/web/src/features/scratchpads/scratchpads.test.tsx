import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { merge } from "./api";

const pad = (extra = {}) => ({
  id: "p1",
  title: "Plan",
  body: "Start",
  template: "blank",
  created_at: 1,
  updated_at: 10,
  ...extra,
});

describe("scratchpads", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("lists scratchpads and starts one from a template", async () => {
    const { host, router } = renderApp("/chat/scratchpads", {
      "GET /api/scratchpads": () => [pad()],
      "POST /api/scratchpads": () => pad({ id: "p2" }),
      "GET /api/scratchpads/p2": () => pad({ id: "p2" }),
    });
    expect(await screen.findByRole("link", { name: /Plan/ })).toHaveAttribute(
      "href",
      "/chat/scratchpads/p1",
    );
    await userEvent.click(screen.getByRole("button", { name: "Meeting notes" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/chat/scratchpads/p2"));
    expect(
      host.calls.find((c) => c.method === "POST" && c.path === "/api/scratchpads")?.body,
    ).toMatchObject({
      title: "Meeting notes",
      template: "meeting",
    });
  });

  it("saves as you type, from the version it showed", async () => {
    const { host } = renderApp("/chat/scratchpads/p1", {
      "GET /api/scratchpads/p1": () => pad(),
      "PUT /api/scratchpads/p1": ({ body }) => pad({ ...(body as object), updated_at: 11 }),
    });
    const notes = await screen.findByRole("textbox", { name: "Notes" });
    await userEvent.type(notes, " now");
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Saved"), {
      timeout: 3000,
    });
    expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({
      title: "Plan",
      body: "Start now",
      base: 10,
    });
  });

  it("keeps both texts when the chat changed the scratchpad meanwhile", async () => {
    let puts = 0;
    renderApp("/chat/scratchpads/p1", {
      "GET /api/scratchpads/p1": () =>
        puts === 0 ? pad() : pad({ body: "Start\nfrom chat", updated_at: 12 }),
      "PUT /api/scratchpads/p1": ({ body }) => {
        puts += 1;
        if (puts === 1) return new Response(JSON.stringify({ error: "changed" }), { status: 409 });
        return pad({ ...(body as object), updated_at: 13 });
      },
    });
    const notes = await screen.findByRole("textbox", { name: "Notes" });
    await userEvent.type(notes, "!");
    expect(await screen.findByRole("alert", {}, { timeout: 3000 })).toHaveTextContent(
      "The chat added text",
    );
    expect(notes).toHaveValue("Start!\nfrom chat");
  });

  it("restores a version and promotes to the Wiki", async () => {
    const { host } = renderApp("/chat/scratchpads/p1", {
      "GET /api/scratchpads/p1": () => pad(),
      "GET /api/scratchpads/p1/versions": () => [
        { seq: 1, title: "Plan", body: "Old", saved_at: 5, source: "create" },
      ],
      "POST /api/scratchpads/p1/versions/1/restore": () => pad({ body: "Old", updated_at: 20 }),
      "POST /api/scratchpads/p1/promote/wiki": () => pad({ wiki_page_id: "w1" }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Versions" }));
    const list = await screen.findByRole("list", { name: "Versions" });
    await userEvent.click(within(list).getByRole("button", { name: /Restore the version/ }));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Notes" })).toHaveValue("Old"));
    await userEvent.click(screen.getByRole("button", { name: "Promote to Wiki" }));
    expect(await screen.findByText("Saved to the Wiki.")).toBeInTheDocument();
    expect(host.calls.some((c) => c.path === "/api/scratchpads/p1/promote/wiki")).toBe(true);
  });

  it("opens the chat beside the notes", async () => {
    renderApp("/chat/scratchpads/p1", {
      "GET /api/scratchpads/p1": () => pad(),
      "POST /api/scratchpads/p1/chat": () => ({ id: "c9", kind: "chat", title: "Notes chat" }),
      "GET /api/sessions/c9": () => ({ id: "c9", kind: "chat", title: "Notes chat" }),
      "GET /api/sessions/c9/events": () => [],
    });
    await userEvent.click(await screen.findByRole("button", { name: "Chat" }));
    const aside = await screen.findByRole("complementary", { name: "Chat" });
    expect(await within(aside).findByRole("heading", { name: "Notes chat" })).toBeInTheDocument();
  });

  it("merges the chat's addition after the shared start", () => {
    expect(merge("a", "a", "ab")).toBe("ab");
    expect(merge("a", "ac", "a")).toBe("ac");
    expect(merge("a", "a\nc", "ab")).toBe("ab\nc");
    expect(merge("a", "z", "ab")).toBe("ab\n\nz");
  });
});
