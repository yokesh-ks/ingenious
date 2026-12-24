import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { GalleryPlaybook, PlaybookRun, Project } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { isLive, keyOf, matches, progress } from "./api";
import { runState, stepLabel } from "./playbooks-page";

const entry = (title: string, tags: string[], pkg: string | null = null): GalleryPlaybook => ({
  playbook: {
    name: title.toLowerCase().replaceAll(" ", "-"),
    title,
    description: "Reads the overnight mail.",
    version: 1,
    tags,
    overview: "",
    steps: [
      { title: "Read", prompt: "Read it", risky: false },
      { title: "Push", prompt: "Push it", risky: true },
    ],
  },
  package_id: pkg ? `local.${pkg}` : null,
  package_name: pkg,
});

const run = (fields: Partial<PlaybookRun> = {}): PlaybookRun => ({
  id: "r1",
  name: "morning-triage",
  title: "Morning Triage",
  project_id: "p1",
  session_id: "s1",
  status: "waiting",
  current_step: 1,
  steps: [
    { title: "Read", risky: false, status: "done" },
    { title: "Push", risky: true, status: "waiting" },
  ],
  error: null,
  resumable: false,
  created_at: 1,
  updated_at: Date.now(),
  ...fields,
});

const project: Project = {
  id: "p1",
  name: "api",
  path: "/work/api",
  last_opened_at: 1,
  missing: false,
  allow_network: false,
};

describe("playbooks", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("searches every word, keys entries and reads run states", () => {
    const triage = entry("Morning Triage", ["daily"]);
    const notes = entry("Release Notes", ["git"], "acme-tools");
    expect(matches(triage, "")).toBe(true);
    expect(matches(triage, "daily overnight")).toBe(true);
    expect(matches(triage, "daily git")).toBe(false);
    expect(matches(notes, "acme")).toBe(true);
    expect(keyOf(notes)).toBe("local.acme-tools/release-notes");
    expect(progress(run({ current_step: 0 }))).toEqual([1, 2]);
    expect(progress(run({ current_step: 2 }))).toEqual([2, 2]);
    expect(isLive(run({ status: "paused" }))).toBe(false);
    expect(runState("odd")[0]).toBe("Stopped");
    expect(stepLabel("approved")).toBe("Running");
  });

  it("filters the gallery and starts a run in a repository", async () => {
    let runs: PlaybookRun[] = [];
    const { host } = renderApp("/playbooks", {
      "GET /api/playbooks": () => [
        entry("Morning Triage", ["daily"]),
        entry("Release Notes", ["git"], "acme-tools"),
      ],
      "GET /api/repositories": () => [project],
      "GET /api/playbooks/runs": () => runs,
      "POST /api/playbooks/runs": () => {
        runs = [run({ status: "running", current_step: 0 })];
        return runs[0];
      },
    });
    expect(await screen.findByText("Release Notes")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "git" }));
    expect(screen.queryByText("Morning Triage")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "git" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Search playbooks" }), "morning");
    expect(screen.queryByText("Release Notes")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Run Morning Triage" }));
    await userEvent.click(
      within(screen.getByRole("form", { name: "Start run" })).getByRole("button", {
        name: "Start run",
      }),
    );
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "POST" && c.path === "/api/playbooks/runs")?.body,
      ).toEqual({
        project_id: "p1",
        name: "morning-triage",
        text: null,
        package_id: null,
      }),
    );
    expect(await screen.findByRole("list", { name: "Runs" })).toBeInTheDocument();
  });

  it("checks a pasted playbook before it may run", async () => {
    const { host } = renderApp("/playbooks", {
      "GET /api/playbooks": () => [],
      "GET /api/repositories": () => [project],
      "GET /api/playbooks/runs": () => [],
      "POST /api/playbooks/validate": ({ body }) =>
        (body as { text: string }).text.includes("bad")
          ? { playbook: null, problems: [{ line: 2, message: "A step needs a prompt." }] }
          : { playbook: entry("Mine", []).playbook, problems: [] },
      "POST /api/playbooks/runs": () => run(),
    });
    const text = await screen.findByRole("textbox", { name: "Playbook text" });
    const startButtons = () => screen.getAllByRole("button", { name: "Start run" });
    await userEvent.type(text, "bad playbook");
    await userEvent.click(screen.getByRole("button", { name: "Check playbook" }));
    expect(await screen.findByText("Line 2: A step needs a prompt.")).toBeInTheDocument();
    expect(startButtons().at(-1)).toBeDisabled();
    await userEvent.clear(text);
    await userEvent.type(text, "good playbook");
    expect(startButtons().at(-1)).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Check playbook" }));
    expect(await screen.findByText(/is ready to run/)).toBeInTheDocument();
    await userEvent.click(startButtons().at(-1) as HTMLElement);
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/playbooks/runs" && c.method === "POST")?.body,
      ).toEqual({
        project_id: "p1",
        name: null,
        text: "good playbook",
        package_id: null,
      }),
    );
  });

  it("approves a waiting step", async () => {
    const { host } = renderApp("/playbooks", {
      "GET /api/playbooks": () => [],
      "GET /api/repositories": () => [project],
      "GET /api/playbooks/runs": () => [run()],
      "POST /api/playbooks/runs/r1/approve": () => run({ status: "running" }),
    });
    expect(
      await screen.findByText("“Push” waits for your approval before it runs."),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Approve and run" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/playbooks/runs/r1/approve")).toBe(true),
    );
    expect(screen.getByRole("link", { name: "Open session" })).toHaveAttribute(
      "href",
      "/repositories/p1/sessions/s1",
    );
  });
});
