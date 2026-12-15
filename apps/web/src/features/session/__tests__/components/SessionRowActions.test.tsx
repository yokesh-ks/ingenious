import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChatFolder, Project, Session } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import SessionRowActions from "../../components/SessionRowActions";

const project: Project = {
  id: "p1",
  name: "ingenious",
  path: "/f",
  last_opened_at: 1,
  missing: false,
  allow_network: false,
};

const session: Session = {
  id: "s1",
  project_id: "p1",
  kind: "project",
  folder: null,
  title: "My session",
  created_at: 1,
  updated_at: 1,
  running: false,
  model: null,
  approval_mode: "ask",
  pinned: false,
  archived: false,
};

function renderActions(onError = vi.fn()) {
  render(
    <SessionRowActions
      session={session}
      project={project}
      active={false}
      nextSessionId={null}
      onError={onError}
    />,
  );
  return onError;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("SessionRowActions", () => {
  it("opens the pull request returned by the server in a new tab", async () => {
    fakeFetch({
      "POST /api/sessions/s1/pull-request": {
        url: "https://github.com/acme/widgets/pull/9",
        number: 9,
      },
    });
    const windowOpen = vi.fn();
    vi.stubGlobal("open", windowOpen);
    const onError = renderActions();

    await userEvent.click(screen.getByRole("button", { name: /actions for my session/i }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /open pull request/i }));

    expect(windowOpen).toHaveBeenCalledWith(
      "https://github.com/acme/widgets/pull/9",
      "_blank",
      "noopener,noreferrer",
    );
    expect(onError).not.toHaveBeenLastCalledWith(expect.any(String));
  });

  it("exports the session's transcript as a JSON file", async () => {
    fakeFetch({
      "GET /api/sessions/s1/transcript": {
        session_id: "s1",
        project_id: "p1",
        title: "My session",
        exported_at: 1,
        running: false,
        events: [],
      },
    });
    // jsdom has no object URLs.
    Object.assign(URL, {
      createObjectURL: vi.fn(() => "blob:transcript"),
      revokeObjectURL: vi.fn(),
    });
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    const onError = renderActions();

    await userEvent.click(screen.getByRole("button", { name: /actions for my session/i }));
    await userEvent.click(
      await screen.findByRole("menuitem", { name: /export transcript as json/i }),
    );

    await waitFor(() => expect(click).toHaveBeenCalledOnce());
    expect(click.mock.contexts[0]).toHaveProperty("download", "my-session-transcript.json");
    expect(onError).not.toHaveBeenLastCalledWith(expect.any(String));
    click.mockRestore();
  });

  it("reports a failure to open a pull request without losing the session", async () => {
    fakeFetch({
      "POST /api/sessions/s1/pull-request": () => ({
        status: 400,
        body: { error: "connect a GitHub account in Settings first" },
      }),
    });
    const onError = renderActions();

    await userEvent.click(screen.getByRole("button", { name: /actions for my session/i }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /open pull request/i }));

    expect(onError).toHaveBeenLastCalledWith(expect.stringContaining("connect a GitHub account"));
    expect(screen.getByRole("button", { name: /actions for my session/i })).toBeInTheDocument();
  });

  describe("Move to folder", () => {
    const chat: Session = {
      ...session,
      id: "c1",
      project_id: null,
      kind: "chat",
      title: "Bonjour",
      chat_folder_id: "f1",
    };
    const folders: ChatFolder[] = [
      { id: "f1", name: "French", instruction: "", created_at: 1, files: [] },
      { id: "f2", name: "German", instruction: "", created_at: 1, files: [] },
    ];

    function renderChat() {
      render(
        <SessionRowActions
          session={chat}
          project={null}
          active={false}
          nextSessionId={null}
          onError={vi.fn()}
          chatFolders={folders}
        />,
      );
    }

    async function openSubmenu() {
      await userEvent.click(screen.getByRole("button", { name: "Actions for Bonjour" }));
      await userEvent.click(await screen.findByRole("menuitem", { name: /move to folder/i }));
    }

    it("lists the folders and No folder, the current folder not offered", async () => {
      fakeFetch({});
      renderChat();
      await openSubmenu();

      expect(await screen.findByRole("menuitem", { name: "French" })).toHaveAttribute(
        "aria-disabled",
        "true",
      );
      expect(screen.getByRole("menuitem", { name: "German" })).not.toHaveAttribute("aria-disabled");
      expect(screen.getByRole("menuitem", { name: /no folder/i })).toBeInTheDocument();
    });

    it("moves the chat into another folder, and out of any", async () => {
      const fetch = fakeFetch({ "PATCH /api/sessions/c1": chat });
      renderChat();
      await openSubmenu();
      await userEvent.click(await screen.findByRole("menuitem", { name: "German" }));
      await waitFor(() =>
        expect(fetch).toHaveBeenCalledWith(
          "/api/sessions/c1",
          expect.objectContaining({
            method: "PATCH",
            body: JSON.stringify({ chat_folder_id: "f2" }),
          }),
        ),
      );

      await openSubmenu();
      await userEvent.click(await screen.findByRole("menuitem", { name: /no folder/i }));
      await waitFor(() =>
        expect(fetch).toHaveBeenCalledWith(
          "/api/sessions/c1",
          expect.objectContaining({ body: JSON.stringify({ chat_folder_id: null }) }),
        ),
      );
    });

    it("is not offered for a project's session", async () => {
      fakeFetch({});
      renderActions();
      await userEvent.click(screen.getByRole("button", { name: "Actions for My session" }));
      await screen.findByRole("menuitem", { name: /rename/i });
      expect(screen.queryByRole("menuitem", { name: /move to folder/i })).toBeNull();
    });
  });
});
