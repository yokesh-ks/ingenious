import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";

const feed = {
  topics: [{ id: "t1", name: "Rust", fetched_at: Date.now() - 60_000 }],
  items: [
    {
      id: "i1",
      topic_id: "t1",
      title: "Rust 2.0 is out",
      url: "https://example.com/r",
      snippet: "Big news",
      engine: "ddg",
    },
  ],
};

describe("Discover", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("shows followed topics and starts a chat about a story", async () => {
    const { host, router } = renderApp("/chat/discover", {
      "GET /api/discover": () => feed,
      "POST /api/discover/items/i1/chat": () => ({ id: "s5" }),
      "GET /api/sessions/s5": () => ({ id: "s5", kind: "chat", title: "Rust" }),
      "GET /api/sessions/s5/events": () => [],
      "GET /api/chats": () => [],
      "GET /api/chat-folders": () => [],
    });
    const section = await screen.findByRole("region", { name: "Rust" });
    expect(within(section).getByRole("link", { name: /Rust 2.0 is out/ })).toHaveAttribute(
      "target",
      "_blank",
    );
    await userEvent.click(within(section).getByRole("button", { name: "Chat about this" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/chats/s5"));
    expect(host.calls.find((c) => c.path.endsWith("/chat"))?.body).toEqual({
      prompt: "Tell me more about this story.",
    });
  });

  it("follows and unfollows a topic", async () => {
    const { host } = renderApp("/chat/discover", {
      "GET /api/discover": () => feed,
      "POST /api/discover/topics": () => ({ id: "t2", name: "Gardening" }),
      "DELETE /api/discover/topics/t1": () => undefined,
    });
    await userEvent.type(
      await screen.findByRole("textbox", { name: "Topic to follow" }),
      "Gardening",
    );
    await userEvent.click(screen.getByRole("button", { name: "Follow" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/discover/topics")?.body).toEqual({
        name: "Gardening",
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Stop following Rust" }));
    await waitFor(() => expect(host.calls.some((c) => c.method === "DELETE")).toBe(true));
  });
});
