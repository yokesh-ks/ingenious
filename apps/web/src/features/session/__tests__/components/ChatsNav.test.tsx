import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ChatFolder, Session } from "@/api/types";
import { SidebarProvider } from "@/components/ui/sidebar";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket } from "@/test/fake-socket";
import ChatsNav from "../../components/ChatsNav";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
  window.history.replaceState(null, "", "/");
});
afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

function chat(id: string, title: string, extra: Partial<Session> = {}): Session {
  return {
    id,
    project_id: null,
    kind: "chat",
    folder: null,
    title,
    created_at: 1,
    updated_at: 1,
    running: false,
    model: null,
    approval_mode: "ask",
    pinned: false,
    archived: false,
    ...extra,
  };
}

function renderNav() {
  return render(
    <SidebarProvider>
      <ChatsNav />
    </SidebarProvider>,
  );
}

describe("ChatsNav", () => {
  it("lists the chats, linking each to its page", async () => {
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [chat("c1", "Plan the trip", { pinned: true }), chat("c2", "Notes")],
    });
    renderNav();
    const link = await screen.findByRole("link", { name: /plan the trip/i });
    expect(link).toHaveAttribute("href", "/chats/c1");
    expect(screen.getByLabelText("Pinned")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Notes" })).toHaveAttribute("href", "/chats/c2");
  });

  it("marks the open chat", async () => {
    window.history.replaceState(null, "", "/chats/c2");
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [chat("c1", "One"), chat("c2", "Two")],
    });
    renderNav();
    expect(await screen.findByRole("link", { name: "Two" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("starts a new chat from the header icon and opens it", async () => {
    const fetch = fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [],
      "POST /api/chats": chat("c9", "New session"),
    });
    renderNav();
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "New chat" }));

    expect(window.location.pathname).toBe("/chats/c9");
    expect(fetch).toHaveBeenCalledWith("/api/chats", expect.objectContaining({ method: "POST" }));
  });

  it("shows why a chat could not start", async () => {
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [],
      "POST /api/chats": () => ({ status: 409, body: { error: "No model provider is set up" } }),
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "New chat" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No model provider is set up");
    expect(window.location.pathname).toBe("/");
  });

  it("pins a chat and shows the pinned chats first", async () => {
    let pinned = false;
    const fetch = fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": () => ({
        body: pinned
          ? [chat("c2", "Older", { pinned: true }), chat("c1", "Newer")]
          : [chat("c1", "Newer"), chat("c2", "Older")],
      }),
      "PATCH /api/sessions/c2": () => {
        pinned = true;
        return { body: chat("c2", "Older", { pinned: true }) };
      },
    });
    renderNav();
    await screen.findByRole("link", { name: "Older" });
    expect(screen.getAllByRole("link").map((l) => l.textContent)).toEqual(["Newer", "Older"]);

    await userEvent.click(screen.getByRole("button", { name: "Pin Older" }));

    await screen.findByLabelText("Pinned");
    expect(screen.getAllByRole("link").map((l) => l.textContent)).toEqual(["Older", "Newer"]);
    expect(fetch).toHaveBeenCalledWith(
      "/api/sessions/c2",
      expect.objectContaining({ method: "PATCH", body: JSON.stringify({ pinned: true }) }),
    );
  });

  it("offers no fork, pull request or open-folder items for a chat", async () => {
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [chat("c1", "Notes")],
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "Actions for Notes" }));

    expect(await screen.findByRole("menuitem", { name: /rename/i })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: /pin chat/i })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: /archive chat/i })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: /delete chat/i })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: /fork/i })).toBeNull();
    expect(screen.queryByRole("menuitem", { name: /pull request/i })).toBeNull();
    expect(screen.queryByRole("menuitem", { name: /open in/i })).toBeNull();
  });

  it("archives a chat out of the list", async () => {
    let archived = false;
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": () => ({
        body: [chat("c1", "Notes", { archived }), chat("c2", "Plan")],
      }),
      "PATCH /api/sessions/c1": () => {
        archived = true;
        return { body: chat("c1", "Notes", { archived: true }) };
      },
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "Archive Notes" }));
    await waitFor(() => expect(screen.queryByRole("link", { name: "Notes" })).toBeNull());
    expect(screen.getByRole("link", { name: "Plan" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Archived (1)" })).toBeInTheDocument();
  });

  it("keeps archived chats under an Archived group, from where they are restored", async () => {
    let archived = true;
    const fetch = fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": () => ({ body: [chat("c1", "Notes", { archived }), chat("c2", "Plan")] }),
      "PATCH /api/sessions/c1": () => {
        archived = false;
        return { body: chat("c1", "Notes") };
      },
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "Archived (1)" }));
    expect(screen.getByRole("link", { name: "Notes" })).toHaveAttribute("href", "/chats/c1");

    await userEvent.click(screen.getByRole("button", { name: "Restore Notes" }));

    await waitFor(() => expect(screen.queryByRole("button", { name: /archived/i })).toBeNull());
    expect(screen.getByRole("link", { name: "Notes" })).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledWith(
      "/api/sessions/c1",
      expect.objectContaining({ method: "PATCH", body: JSON.stringify({ archived: false }) }),
    );
  });

  it("asks before deleting a chat, naming it and its files, then leaves it", async () => {
    window.history.replaceState(null, "", "/chats/c1");
    let deleted = false;
    const fetch = fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": () => ({ body: deleted ? [] : [chat("c1", "Notes")] }),
      "DELETE /api/sessions/c1": () => {
        deleted = true;
        return { body: chat("c1", "Notes") };
      },
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "Actions for Notes" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /delete chat/i }));

    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent('Delete chat "Notes"?');
    expect(dialog).toHaveTextContent(/deletes its scratch folder with every file in it/i);
    expect(fetch).not.toHaveBeenCalledWith("/api/sessions/c1", expect.anything());

    await userEvent.click(within(dialog).getByRole("button", { name: "Delete chat" }));

    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(fetch).toHaveBeenCalledWith(
      "/api/sessions/c1",
      expect.objectContaining({ method: "DELETE" }),
    );
    expect(window.location.pathname).toBe("/");
    expect(await screen.findByText(/no chats yet/i)).toBeInTheDocument();
  });

  it("keeps the chat and shows why when the server refuses to delete it", async () => {
    fakeFetch({
      "GET /api/chat-folders": [],
      "GET /api/chats": [chat("c1", "Notes", { running: true })],
      "DELETE /api/sessions/c1": () => ({
        status: 409,
        body: { error: "stop the session before deleting it" },
      }),
    });
    renderNav();
    await userEvent.click(await screen.findByRole("button", { name: "Actions for Notes" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /delete chat/i }));
    const dialog = await screen.findByRole("alertdialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete chat" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("stop the session");
    // The dialog hides the page behind it from assistive tech while it is open.
    expect(screen.getByRole("link", { name: /notes/i, hidden: true })).toBeInTheDocument();
  });

  describe("chat folders", () => {
    const french: ChatFolder = {
      id: "f1",
      name: "French",
      instruction: "Answer in French.",
      created_at: 1,
      files: [],
    };

    it("lists each folder with its chats, and the other chats after them", async () => {
      fakeFetch({
        "GET /api/chat-folders": [french],
        "GET /api/chats": [chat("c1", "Bonjour", { chat_folder_id: "f1" }), chat("c2", "Notes")],
      });
      renderNav();
      const folder = await screen.findByRole("button", { name: "French" });
      const link = await screen.findByRole("link", { name: "Bonjour" });
      expect(folder.closest("li")).toContainElement(link);
      expect(folder.closest("li")).not.toContainElement(
        screen.getByRole("link", { name: "Notes" }),
      );
    });

    it("creates a folder with a name and an instruction", async () => {
      const fetch = fakeFetch({
        "GET /api/chat-folders": [],
        "GET /api/chats": [],
        "POST /api/chat-folders": french,
      });
      renderNav();
      await userEvent.click(await screen.findByRole("button", { name: "New folder" }));
      const dialog = await screen.findByRole("dialog");
      await userEvent.type(within(dialog).getByLabelText("Name"), "French");
      await userEvent.type(within(dialog).getByLabelText("Instruction"), "Answer in French.");
      await userEvent.click(within(dialog).getByRole("button", { name: "Create folder" }));

      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
      expect(fetch).toHaveBeenCalledWith(
        "/api/chat-folders",
        expect.objectContaining({
          method: "POST",
          body: JSON.stringify({ name: "French", instruction: "Answer in French." }),
        }),
      );
    });

    it("starts a chat in a folder from the folder's own icon", async () => {
      const fetch = fakeFetch({
        "GET /api/chat-folders": [french],
        "GET /api/chats": [],
        "POST /api/chats": chat("c9", "New session", { chat_folder_id: "f1" }),
      });
      renderNav();
      await userEvent.click(await screen.findByRole("button", { name: "New chat in French" }));

      expect(window.location.pathname).toBe("/chats/c9");
      expect(fetch).toHaveBeenCalledWith(
        "/api/chats",
        expect.objectContaining({ method: "POST", body: JSON.stringify({ folder_id: "f1" }) }),
      );
    });

    it("edits a folder's instruction from its menu", async () => {
      const fetch = fakeFetch({
        "GET /api/chat-folders": [french],
        "GET /api/chats": [],
        "PATCH /api/chat-folders/f1": { ...french, instruction: "Answer in German." },
      });
      renderNav();
      await userEvent.click(
        await screen.findByRole("button", { name: "Actions for folder French" }),
      );
      await userEvent.click(await screen.findByRole("menuitem", { name: /edit folder/i }));
      const dialog = await screen.findByRole("dialog");
      const instruction = within(dialog).getByLabelText("Instruction");
      expect(instruction).toHaveValue("Answer in French.");
      expect(dialog).toHaveTextContent(/affects only chats started afterwards/i);
      await userEvent.clear(instruction);
      await userEvent.type(instruction, "Answer in German.");
      await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));

      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
      expect(fetch).toHaveBeenCalledWith(
        "/api/chat-folders/f1",
        expect.objectContaining({
          method: "PATCH",
          body: JSON.stringify({ name: "French", instruction: "Answer in German." }),
        }),
      );
    });
    it("files a chat dragged onto a folder under it", async () => {
      const fetch = fakeFetch({
        "GET /api/chat-folders": [french],
        "GET /api/chats": [chat("c2", "Notes")],
        "PATCH /api/sessions/c2": chat("c2", "Notes", { chat_folder_id: "f1" }),
      });
      renderNav();
      const link = await screen.findByRole("link", { name: "Notes" });
      const folder = screen.getByRole("button", { name: "French" }).closest("li") as HTMLElement;
      const data = new Map<string, string>();
      const dataTransfer = {
        setData: (type: string, value: string) => data.set(type, value),
        getData: (type: string) => data.get(type) ?? "",
        get types() {
          return [...data.keys()];
        },
        effectAllowed: "",
        dropEffect: "",
      };
      fireEvent.dragStart(link, { dataTransfer });
      fireEvent.dragOver(folder, { dataTransfer });
      fireEvent.drop(folder, { dataTransfer });

      await waitFor(() =>
        expect(fetch).toHaveBeenCalledWith(
          "/api/sessions/c2",
          expect.objectContaining({
            method: "PATCH",
            body: JSON.stringify({ chat_folder_id: "f1" }),
          }),
        ),
      );
    });
  });
});
