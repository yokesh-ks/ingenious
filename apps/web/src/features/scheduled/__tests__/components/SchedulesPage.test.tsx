import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schedule } from "@/api/types";
import { catalog } from "@/test/catalog";
import { fakeFetch } from "@/test/fake-fetch";
import SchedulesPage from "../../components/SchedulesPage";
import { formatWhen } from "../../model/rules";

afterEach(() => vi.unstubAllGlobals());

const NEXT = Date.UTC(2026, 11, 16, 9, 0);

const digest: Schedule = {
  id: "s1",
  name: "Morning digest",
  prompt: "Summarise the news",
  rule: { kind: "daily", hour: 9, minute: 0 },
  model: { provider: "anthropic", model: "claude-opus-5-5", effort: "high" },
  folder_id: null,
  paused: false,
  created_at: 1,
  rule_set_at: 1,
  target: { kind: "new" },
  reserved_session_id: null,
  state: "active",
  ended_at: null,
  template: null,
  next_run_at: NEXT,
};

describe("SchedulesPage", () => {
  it("lists each schedule with its rule, model and next run time", async () => {
    fakeFetch({ "GET /api/schedules": [digest], "GET /api/models": catalog });
    render(<SchedulesPage />);
    const item = await screen.findByRole("listitem");
    expect(item).toHaveTextContent("Morning digest");
    expect(item).toHaveTextContent("Every day at 09:00");
    expect(item).toHaveTextContent("Claude Opus 5.5");
    expect(within(item).getByText(formatWhen(NEXT))).toBeInTheDocument();
  });

  it("creates a schedule and shows it in the list", async () => {
    const created = { ...digest, id: "s2", name: "Build check" };
    const fetch = fakeFetch({
      "GET /api/schedules": [],
      "GET /api/models": catalog,
      "POST /api/schedules": created,
    });
    render(<SchedulesPage />);
    expect(await screen.findByText(/no schedules yet/i)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /new schedule/i }));
    await userEvent.type(screen.getByLabelText("Name"), "Build check");
    await userEvent.type(screen.getByLabelText("Prompt"), "Check the build");
    await userEvent.click(screen.getByRole("button", { name: "Create schedule" }));
    expect(await screen.findByRole("listitem")).toHaveTextContent("Build check");
    expect(screen.queryByRole("form", { name: "New schedule" })).not.toBeInTheDocument();
    const post = fetch.mock.calls.find(([, init]) => init?.method === "POST");
    expect(JSON.parse(String(post?.[1]?.body))).toMatchObject({
      name: "Build check",
      rule: { kind: "daily", hour: 9, minute: 0 },
    });
  });

  it("keeps the form open with the server's reason when a schedule is refused", async () => {
    fakeFetch({
      "GET /api/schedules": [],
      "GET /api/models": catalog,
      "POST /api/schedules": () => ({
        status: 400,
        body: { error: "this repeat rule never runs" },
      }),
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: /new schedule/i }));
    await userEvent.type(screen.getByLabelText("Name"), "Never");
    await userEvent.type(screen.getByLabelText("Prompt"), "go");
    await userEvent.click(screen.getByRole("button", { name: "Create schedule" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("never runs");
  });

  it("opens a schedule's run history", async () => {
    fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "GET /api/schedules/s1/runs": [],
    });
    render(<SchedulesPage />);
    const toggle = await screen.findByRole("button", { name: "Run history of Morning digest" });
    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(await screen.findByText("No runs yet.")).toBeInTheDocument();
  });

  it("pauses a schedule and resumes it with a new next run", async () => {
    const later = NEXT + 86_400_000;
    fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "POST /api/schedules/s1/pause": { ...digest, paused: true, next_run_at: null },
      "POST /api/schedules/s1/resume": { ...digest, next_run_at: later },
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: "Pause Morning digest" }));
    const item = await screen.findByRole("listitem");
    expect(await within(item).findByText("Paused")).toBeInTheDocument();
    expect(item).toHaveTextContent("No next run while paused");
    await userEvent.click(screen.getByRole("button", { name: "Resume Morning digest" }));
    expect(await within(item).findByText(formatWhen(later))).toBeInTheDocument();
    expect(within(item).queryByText("Paused")).not.toBeInTheDocument();
  });

  it("runs a schedule now and shows the run in its history", async () => {
    const run = {
      id: "r1",
      schedule_id: "s1",
      session_id: "chat-1",
      due_at: NEXT,
      started_at: NEXT,
      finished_at: null,
      status: "running",
      late: false,
      error: null,
      files: [],
    };
    const fetch = fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "POST /api/schedules/s1/run": run,
      "GET /api/schedules/s1/runs": [run],
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: "Run Morning digest now" }));
    expect(await screen.findByRole("list", { name: "Run history" })).toHaveTextContent("Running");
    expect(fetch.mock.calls.some(([, init]) => init?.method === "POST")).toBe(true);
  });

  it("says why Run now was refused", async () => {
    fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "POST /api/schedules/s1/run": () => ({
        status: 409,
        body: { error: "a run of this schedule is still going" },
      }),
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: "Run Morning digest now" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("still going");
  });

  it("edits a schedule in place", async () => {
    const fetch = fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "PATCH /api/schedules/s1": { ...digest, name: "Evening digest" },
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: "Edit Morning digest" }));
    const form = screen.getByRole("form", { name: "Edit Morning digest" });
    const name = within(form).getByLabelText("Name");
    expect(name).toHaveValue("Morning digest");
    await userEvent.clear(name);
    await userEvent.type(name, "Evening digest");
    await userEvent.click(within(form).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Evening digest")).toBeInTheDocument();
    const patch = fetch.mock.calls.find(([, init]) => init?.method === "PATCH");
    expect(JSON.parse(String(patch?.[1]?.body))).toMatchObject({
      name: "Evening digest",
      rule: digest.rule,
      model: digest.model,
    });
  });

  it("asks before deleting a schedule, and says its chats stay", async () => {
    const fetch = fakeFetch({
      "GET /api/schedules": [digest],
      "GET /api/models": catalog,
      "DELETE /api/schedules/s1": null,
    });
    render(<SchedulesPage />);
    await userEvent.click(await screen.findByRole("button", { name: "Delete Morning digest" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("chats its runs created stay");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(fetch.mock.calls.some(([, init]) => init?.method === "DELETE")).toBe(false);

    await userEvent.click(screen.getByRole("button", { name: "Delete Morning digest" }));
    await userEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }),
    );
    expect(await screen.findByText(/no schedules yet/i)).toBeInTheDocument();
    expect(fetch.mock.calls.some(([, init]) => init?.method === "DELETE")).toBe(true);
  });
});
