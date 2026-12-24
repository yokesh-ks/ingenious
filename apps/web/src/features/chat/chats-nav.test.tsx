import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HostProvider, LiveProvider } from "@/host";
import type { ChatFolder, Session } from "@/protocol";
import { makeRouter } from "@/router";
import { fakeHost } from "@/test/fake-host";
import { groupChats } from "./chats-nav";

const chat = (id: string, extra: Partial<Session> = {}) =>
  ({
    id,
    title: id,
    updated_at: 1,
    pinned: false,
    archived: false,
    running: false,
    ...extra,
  }) as Session;
const folder = (id: string, name: string) => ({ id, name }) as ChatFolder;

describe("chat list", () => {
  it("groups pinned chats, chat projects and recent chats, without archived ones", () => {
    const groups = groupChats(
      [
        chat("a", { pinned: true }),
        chat("b", { chat_folder_id: "f1" }),
        chat("c", { updated_at: 5 }),
        chat("d", { updated_at: 9 }),
        chat("e", { archived: true }),
      ],
      [folder("f1", "Taxes"), folder("f2", "Garden")],
    );
    expect(groups.pinned.map((c) => c.id)).toEqual(["a"]);
    expect(groups.folders.map((g) => [g.folder.name, g.chats.map((c) => c.id)])).toEqual([
      ["Garden", []],
      ["Taxes", ["b"]],
    ]);
    expect(groups.recent.map((c) => c.id)).toEqual(["d", "c"]);
  });

  it("starts a new chat and opens it", async () => {
    const host = fakeHost({
      "GET /api/chats": () => [chat("old", { title: "Trip ideas" })],
      "GET /api/chat-folders": () => [],
      "POST /api/chats": () => chat("new", { title: "" }),
      "GET /api/sessions/new": () => chat("new", { title: "" }),
      "GET /api/sessions/new/events": () => [],
    });
    const router = makeRouter(createMemoryHistory({ initialEntries: ["/chat"] }));
    render(
      <HostProvider client={host.client()}>
        <LiveProvider>
          <RouterProvider router={router} />
        </LiveProvider>
      </HostProvider>,
    );
    const nav = await screen.findByRole("navigation", { name: "Chats" });
    expect(await within(nav).findByRole("link", { name: "Trip ideas" })).toBeInTheDocument();
    await userEvent.click(within(nav).getByRole("button", { name: "New chat" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/chats/new"));
    expect(
      await screen.findByText("No messages yet. Send a task to get started."),
    ).toBeInTheDocument();
  });
});
