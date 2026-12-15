import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Project, Session } from "@/api/types";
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
});
