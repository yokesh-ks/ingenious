import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Prerequisite, Project, ProviderKeyStatus } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import OnboardingGuide, { missingForFirstTask } from "../../components/OnboardingGuide";

afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

const anthropic: ProviderKeyStatus = {
  provider: "anthropic",
  name: "Anthropic",
  description: "Direct access to Claude models",
  hint: null,
  source: null,
  env_var: "ANTHROPIC_API_KEY",
  custom: false,
  base_url: null,
  default_base_url: "https://api.example.com",
  models: null,
  default_models: [{ id: "m1", name: "Model 1" }],
  key_valid: null,
};
const connected: ProviderKeyStatus = { ...anthropic, hint: "…9876", source: "settings" };
const met: Prerequisite[] = [
  { kind: "git", ok: true, detail: "git version 2.43.0" },
  { kind: "sandbox", ok: true, detail: "Commands run in bubblewrap." },
];
const noSandbox: Prerequisite[] = [
  met[0],
  {
    kind: "sandbox",
    ok: false,
    detail: "The agent's commands will not run: bubblewrap (bwrap) is not installed.",
  },
];
const project: Project = {
  id: "p1",
  name: "shop",
  path: "/home/me/shop",
  last_opened_at: 1,
  missing: false,
  allow_network: false,
};

function renderGuide() {
  const onDismiss = vi.fn();
  const onStarted = vi.fn();
  render(<OnboardingGuide onDismiss={onDismiss} onStarted={onStarted} ready={<p>All set up</p>} />);
  return { onDismiss, onStarted };
}

const step = (name: string) => screen.getByRole("listitem", { name });

describe("missingForFirstTask", () => {
  it("names failed prerequisites, then a provider and a project", () => {
    expect(
      missingForFirstTask({ prerequisites: noSandbox, providers: [anthropic], projects: [] }),
    ).toEqual(["command sandbox", "a model provider", "a project"]);
    expect(
      missingForFirstTask({ prerequisites: met, providers: [connected], projects: [project] }),
    ).toEqual([]);
  });
});

describe("OnboardingGuide", () => {
  it("names what is missing before the first task on a first run", async () => {
    fakeFetch({
      "GET /api/prerequisites": noSandbox,
      "GET /api/settings/providers": [anthropic],
      "GET /api/projects": [],
    });
    renderGuide();

    expect(
      await screen.findByText(
        "Before the first task, Ingenious still needs command sandbox, a model provider and a project.",
      ),
    ).toBeInTheDocument();
    const machine = step("Check this machine");
    expect(within(machine).getByRole("img", { name: "Needs attention" })).toBeInTheDocument();
    expect(machine).toHaveTextContent("bubblewrap (bwrap) is not installed");
    expect(machine).toHaveTextContent("git version 2.43.0");
    expect(within(step("Add a model provider")).getByRole("img", { name: "To do" })).toBeVisible();
    expect(step("Run a first task")).toHaveTextContent("Add a model provider and a project first.");
    expect(
      within(step("Run a first task")).getByRole("button", { name: "Start the first task" }),
    ).toBeDisabled();
  });

  it("is no first run when nothing is missing, and shows what it was given instead", async () => {
    fakeFetch({
      "GET /api/prerequisites": met,
      "GET /api/settings/providers": [connected],
      "GET /api/projects": [project],
    });
    renderGuide();

    expect(await screen.findByText("All set up")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Get ready for your first task" })).toBeNull();
  });

  it("shows what it was given when what is set up cannot be read", async () => {
    fakeFetch({
      "GET /api/prerequisites": () => ({ status: 500, body: { error: "boom" } }),
      "GET /api/settings/providers": [anthropic],
      "GET /api/projects": [],
    });
    renderGuide();

    expect(await screen.findByText("All set up")).toBeInTheDocument();
  });

  it("adds a provider key, opens a project and starts the first task without leaving the page", async () => {
    const fetch = fakeFetch({
      "GET /api/prerequisites": met,
      "GET /api/settings/providers": [anthropic],
      "GET /api/projects": [],
      "PUT /api/settings/providers/anthropic/key": connected,
      "POST /api/projects": (init: RequestInit | undefined) => {
        expect(JSON.parse(String(init?.body))).toEqual({ path: "/home/me/shop" });
        return { body: project };
      },
      "POST /api/projects/p1/sessions": { id: "s1", project_id: "p1" },
    });
    const opened = vi.fn();
    window.addEventListener("ingenious:project-opened", opened);
    const { onStarted } = renderGuide();

    await userEvent.click(await screen.findByRole("button", { name: "Connect Anthropic" }));
    const form = screen.getByRole("form", { name: "Connect Anthropic" });
    await userEvent.type(within(form).getByLabelText("Anthropic API key"), "sk-test");
    await userEvent.click(within(form).getByRole("button", { name: "Connect" }));
    expect(await screen.findByText("Connected: Anthropic.")).toBeInTheDocument();
    expect(window.location.pathname).toBe("/");

    const projectStep = step("Open a project");
    await userEvent.type(within(projectStep).getByLabelText("Folder path"), "/home/me/shop");
    await userEvent.click(within(projectStep).getByRole("button", { name: "Open" }));
    expect(await within(projectStep).findByText("shop")).toBeInTheDocument();
    expect(window.location.pathname).toBe("/");
    // The sidebar's project list hears about it.
    expect(opened).toHaveBeenCalledTimes(1);
    window.removeEventListener("ingenious:project-opened", opened);
    expect(
      screen.getByText("Everything is ready. Start your first task below."),
    ).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Start the first task" }));
    await waitFor(() => expect(window.location.pathname).toBe("/projects/p1/sessions/s1"));
    expect(onStarted).toHaveBeenCalledTimes(1);
    expect(fetch.mock.calls.map(([url, init]) => `${init?.method ?? "GET"} ${url}`)).toContain(
      "POST /api/projects/p1/sessions",
    );
  });

  it("opens a project from the folder dialog", async () => {
    fakeFetch({
      "GET /api/prerequisites": met,
      "GET /api/settings/providers": [connected],
      "GET /api/projects": [],
      "POST /api/fs/pick-folder": { path: "/home/me/shop" },
      "POST /api/projects": project,
    });
    renderGuide();

    await userEvent.click(await screen.findByRole("button", { name: "Choose a folder" }));
    expect(
      await within(step("Open a project")).findByRole("img", { name: "Done" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start the first task" })).toBeEnabled();
  });

  it("says why a folder could not be opened", async () => {
    fakeFetch({
      "GET /api/prerequisites": met,
      "GET /api/settings/providers": [connected],
      "GET /api/projects": [],
      "POST /api/projects": () => ({ status: 400, body: { error: "no such folder" } }),
    });
    renderGuide();

    const projectStep = await screen.findByRole("listitem", { name: "Open a project" });
    await userEvent.type(within(projectStep).getByLabelText("Folder path"), "/nope");
    await userEvent.click(within(projectStep).getByRole("button", { name: "Open" }));
    expect(await within(projectStep).findByRole("alert")).toHaveTextContent("no such folder");
  });

  it("checks the machine again on request", async () => {
    let answer = noSandbox;
    fakeFetch({
      "GET /api/prerequisites": () => ({ body: answer }),
      "GET /api/settings/providers": [anthropic],
      "GET /api/projects": [],
    });
    renderGuide();

    await userEvent.click(await screen.findByRole("button", { name: "Check again" }));
    answer = met;
    await userEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(
      await within(step("Check this machine")).findByRole("img", { name: "Done" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check again" })).toBeNull();
  });

  it("can be dismissed", async () => {
    fakeFetch({
      "GET /api/prerequisites": met,
      "GET /api/settings/providers": [anthropic],
      "GET /api/projects": [],
    });
    const { onDismiss } = renderGuide();

    await userEvent.click(await screen.findByRole("button", { name: "Dismiss guide" }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});
