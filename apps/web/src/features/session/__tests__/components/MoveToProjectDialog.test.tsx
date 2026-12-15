import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Session } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { suggestedFolderName } from "../../components/MoveToProjectDialog";
import SessionRowActions from "../../components/SessionRowActions";

const chat: Session = {
  id: "c1",
  project_id: null,
  kind: "chat",
  folder: "/data/chats/c1",
  title: "Sales report",
  created_at: 1,
  updated_at: 1,
  running: false,
  model: null,
  approval_mode: "ask",
  pinned: false,
  archived: false,
};

function renderChatActions() {
  render(
    <SessionRowActions
      session={chat}
      project={null}
      active={false}
      nextSessionId={null}
      onError={vi.fn()}
    />,
  );
}

async function openMoveDialog() {
  await userEvent.click(screen.getByRole("button", { name: /actions for sales report/i }));
  await userEvent.click(await screen.findByRole("menuitem", { name: /move to project/i }));
  return screen.findByRole("dialog");
}

afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

describe("Move to project", () => {
  it("moves the chat to the chosen folder and opens it as a project session", async () => {
    const fetch = fakeFetch({
      "POST /api/fs/pick-folder": { path: "/home/me/work" },
      "POST /api/sessions/c1/move-to-project": {
        ...chat,
        kind: "project",
        project_id: "p7",
        folder: null,
      },
    });
    renderChatActions();
    await openMoveDialog();

    await userEvent.click(screen.getByRole("button", { name: /choose/i }));
    expect(await screen.findByLabelText(/parent folder/i)).toHaveValue("/home/me/work");
    expect(screen.getByLabelText(/project name/i)).toHaveValue("Sales report");
    await userEvent.clear(screen.getByLabelText(/project name/i));
    await userEvent.type(screen.getByLabelText(/project name/i), "sales");
    await userEvent.click(screen.getByRole("button", { name: /^move to project$/i }));

    await waitFor(() => expect(window.location.pathname).toBe("/projects/p7/sessions/c1"));
    const call = fetch.mock.calls.find(([url]) => String(url).endsWith("/move-to-project"));
    expect(JSON.parse(String(call?.[1]?.body))).toEqual({ parent: "/home/me/work", name: "sales" });
  });

  it("shows the server's refusal of a folder that exists and stays open", async () => {
    fakeFetch({
      "POST /api/sessions/c1/move-to-project": () => ({
        status: 409,
        body: { error: "/home/me/work/sales already exists; choose another name" },
      }),
    });
    renderChatActions();
    await openMoveDialog();

    await userEvent.type(screen.getByLabelText(/parent folder/i), "/home/me/work");
    await userEvent.click(screen.getByRole("button", { name: /^move to project$/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/already exists/);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(window.location.pathname).toBe("/");
  });

  it("is offered for a chat only", async () => {
    render(
      <SessionRowActions
        session={{ ...chat, kind: "project", project_id: "p1", folder: null }}
        project={{
          id: "p1",
          name: "p",
          path: "/p",
          last_opened_at: 1,
          missing: false,
          allow_network: false,
        }}
        active={false}
        nextSessionId={null}
        onError={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: /actions for sales report/i }));
    await screen.findByRole("menuitem", { name: /rename/i });
    expect(screen.queryByRole("menuitem", { name: /move to project/i })).toBeNull();
  });

  it("suggests a folder name from the chat's title", () => {
    expect(suggestedFolderName("  Q3: sales/report  ")).toBe("Q3- sales-report");
  });
});
