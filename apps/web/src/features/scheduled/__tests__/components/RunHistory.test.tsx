import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ScheduleRun } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import RunHistory from "../../components/RunHistory";
import { formatDue } from "../../model/rules";

afterEach(() => vi.unstubAllGlobals());

const START = Date.UTC(2026, 11, 16, 9, 0);

const run = (over: Partial<ScheduleRun>): ScheduleRun => ({
  id: "r1",
  schedule_id: "s1",
  session_id: "chat-1",
  due_at: START,
  started_at: START,
  finished_at: START + 200_000,
  status: "completed",
  late: false,
  error: null,
  files: [],
  ...over,
});

describe("RunHistory", () => {
  it("lists each run with its status, duration, chat and result files", async () => {
    fakeFetch({
      "GET /api/schedules/s1/runs": [
        run({
          id: "r2",
          status: "skipped",
          session_id: null,
          finished_at: START,
          error: "the previous run was still going",
        }),
        run({ files: [{ path: "out/date.txt", name: "date.txt" }] }),
      ],
    });
    render(<RunHistory scheduleId="s1" />);
    const [skipped, completed] = await screen.findAllByRole("listitem", { name: "" });
    expect(skipped).toHaveTextContent("Skipped");
    expect(skipped).toHaveTextContent("the previous run was still going");
    expect(within(skipped).queryByRole("link")).not.toBeInTheDocument();
    expect(skipped).not.toHaveTextContent("took");

    expect(completed).toHaveTextContent("Completed");
    expect(completed).toHaveTextContent("took 3m 20s");
    expect(within(completed).getByRole("link", { name: "Open chat" })).toHaveAttribute(
      "href",
      "/chats/chat-1",
    );
    const files = within(completed).getByRole("list", { name: "Result files" });
    expect(files).toHaveTextContent("date.txt");
  });

  it("says when there are no runs yet", async () => {
    fakeFetch({ "GET /api/schedules/s1/runs": [] });
    render(<RunHistory scheduleId="s1" />);
    expect(await screen.findByText("No runs yet.")).toBeInTheDocument();
  });

  it("looks again while a run is going", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      let calls = 0;
      fakeFetch({
        "GET /api/schedules/s1/runs": () => {
          calls += 1;
          return {
            body: [calls === 1 ? run({ status: "running", finished_at: null }) : run({})],
          };
        },
      });
      render(<RunHistory scheduleId="s1" />);
      expect(await screen.findByText("Running")).toBeInTheDocument();
      await vi.advanceTimersByTimeAsync(3000);
      expect(await screen.findByText("Completed")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("marks a run that started late with the time it was due", async () => {
    const due = START - 2 * 3_600_000;
    fakeFetch({ "GET /api/schedules/s1/runs": [run({ late: true, due_at: due })] });
    render(<RunHistory scheduleId="s1" />);
    expect(await screen.findByText(`late (due ${formatDue(due, START)})`)).toBeInTheDocument();
  });

  it("does not mark a run on time as late", async () => {
    fakeFetch({ "GET /api/schedules/s1/runs": [run({})] });
    render(<RunHistory scheduleId="s1" />);
    expect(await screen.findByText("Completed")).toBeInTheDocument();
    expect(screen.queryByText(/late/)).not.toBeInTheDocument();
  });
});
