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
});
