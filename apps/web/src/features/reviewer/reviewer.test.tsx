import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReviewerConfig, ReviewJob, ReviewMemory, ReviewMetrics } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { isRepoName, overridden } from "./config";
import { durationText } from "./metrics";

const job = (fields: Partial<ReviewJob> = {}): ReviewJob => ({
  id: "j1",
  repo: "acme/api",
  number: 42n,
  title: "Add rate limits",
  author: "ann",
  url: "https://github.com/acme/api/pull/42",
  head_sha: "abc123",
  trigger: "opened",
  state: "done",
  verdict: "commented",
  findings: 1n,
  summary: "Looks solid.",
  review_url: null,
  error: null,
  provider: "anthropic",
  model: "claude",
  created_at: BigInt(Date.now() - 60_000),
  started_at: null,
  finished_at: null,
  forge: "github",
  ...fields,
});

const config = (fields: Partial<ReviewerConfig> = {}): ReviewerConfig => ({
  provider: "github",
  enabled: true,
  scope: "all",
  repos: [],
  defaults: {
    model: null,
    gate: "high",
    style: "balanced",
    use_review_md: true,
    guideline_repos: [],
    skip_bot_prs: true,
    resolve_fixed_threads: false,
    focus_areas: [],
    skipped_branches: [],
  },
  overrides: [],
  ...fields,
});

const memory = (fields: Partial<ReviewMemory> = {}): ReviewMemory => ({
  id: "m1",
  repo: null,
  kind: "convention",
  source: "human",
  content: "Prefer early returns.",
  source_ref: null,
  created_at: 1n,
  updated_at: BigInt(Date.now()),
  ...fields,
});

const base = {
  "GET /api/reviewer/jobs": () => [job()],
  "GET /api/reviewer/config": () => config(),
  "GET /api/reviewer/repos": () => ({ connected: true, repos: [], error: null }),
  "GET /api/models": () => ({ providers: [] }),
};

const json = (value: unknown) =>
  JSON.parse(JSON.stringify(value, (_, v) => (typeof v === "bigint" ? Number(v) : v)));

describe("reviewer", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("formats durations and counts overrides", () => {
    expect(durationText(null)).toBe("No data");
    expect(durationText(5 * 60_000)).toBe("5 minutes");
    expect(durationText(3 * 3_600_000)).toBe("3 hours");
    expect(durationText(5 * 86_400_000)).toBe("5 days");
    expect(isRepoName("acme/api")).toBe(true);
    expect(isRepoName("not a repo")).toBe(false);
    expect(
      overridden({
        ...config().defaults,
        repo: "a/b",
        gate: null,
        style: "strict",
        model: null,
        use_review_md: null,
        guideline_repos: null,
        skip_bot_prs: false,
        resolve_fixed_threads: null,
        focus_areas: null,
        skipped_branches: null,
      }),
    ).toBe(2);
  });

  it("lists jobs and opens one into its review, then retries it", async () => {
    const { host } = renderApp("/reviewer", {
      ...base,
      "GET /api/reviewer/jobs": () =>
        json([job({ state: "failed", error: "Model timed out", verdict: null })]),
      "GET /api/reviewer/jobs/j1": () =>
        json({
          job: job({ state: "failed", error: "Model timed out", verdict: null }),
          findings: [
            {
              severity: "major",
              path: "src/a.rs",
              line: 3,
              title: "Unbounded loop",
              body: "Add a limit.",
              inline: true,
              excerpt: [],
            },
          ],
          duration_ms: 1200,
          input_tokens: 10,
          output_tokens: 5,
          cost_usd: 0.01,
          log: "started",
          retry_of: null,
        }),
      "POST /api/reviewer/jobs/j1/retry": () => json(job({ id: "j2", state: "queued" })),
    });
    expect(await screen.findByRole("heading", { level: 1, name: "Reviewer" })).toBeInTheDocument();
    await userEvent.click(await screen.findByText("acme/api #42: Add rate limits"));
    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByText("Unbounded loop")).toBeInTheDocument();
    expect(within(sheet).getByText("Model timed out")).toBeInTheDocument();
    await userEvent.click(within(sheet).getByRole("button", { name: /retry/i }));
    await waitFor(() =>
      expect(
        host.calls.some((c) => c.method === "POST" && c.path === "/api/reviewer/jobs/j1/retry"),
      ).toBe(true),
    );
  });

  it("saves the configuration with a repository override", async () => {
    const store: { saved: ReviewerConfig | null } = { saved: null };
    const { host } = renderApp("/reviewer", {
      ...base,
      "PUT /api/reviewer/config": ({ body }) => (store.saved = body as ReviewerConfig),
    });
    await userEvent.click(await screen.findByRole("tab", { name: "Configuration" }));
    const form = await screen.findByRole("form", { name: "Configuration" });
    await userEvent.click(
      within(form).getByRole("switch", { name: /turn reviewer on|enabled|review pull requests/i }),
    );
    await userEvent.type(within(form).getByRole("textbox", { name: "owner/name" }), "acme/api");
    await userEvent.click(within(form).getByRole("button", { name: /add override/i }));
    expect(await within(form).findByRole("heading", { name: "acme/api" })).toBeInTheDocument();
    await userEvent.click(within(form).getByRole("button", { name: /^save/i }));
    await waitFor(() => expect(store.saved).not.toBeNull());
    expect(store.saved?.enabled).toBe(false);
    expect(store.saved?.overrides.map((o) => o.repo)).toEqual(["acme/api"]);
    expect(host.calls.filter((c) => c.method === "PUT").length).toBe(1);
  });

  it("blocks a selected scope with no repositories", async () => {
    const { host } = renderApp("/reviewer", base);
    await userEvent.click(await screen.findByRole("tab", { name: "Configuration" }));
    const form = await screen.findByRole("form", { name: "Configuration" });
    await userEvent.click(within(form).getByRole("radio", { name: /selected/i }));
    await userEvent.click(within(form).getByRole("button", { name: /^save/i }));
    expect(await within(form).findByRole("alert")).toBeInTheDocument();
    expect(host.calls.some((c) => c.method === "PUT")).toBe(false);
  });

  it("adds memory and clears what matches", async () => {
    let entries = [memory()];
    const { host } = renderApp("/reviewer", {
      ...base,
      "GET /api/reviewer/memory": () => json(entries),
      "POST /api/reviewer/memory": ({ body }) => {
        const next = memory({ id: "m2", content: (body as { content: string }).content });
        entries = [...entries, next];
        return json(next);
      },
      "POST /api/reviewer/memory/clear": () => {
        const removed = entries.length;
        entries = [];
        return { removed };
      },
      "GET /api/reviewer/memory/settings": () => ({
        use_in_reviews: true,
        retention_days: 90,
        max_entries: 500,
        capture_threads: true,
        import_review_md: true,
      }),
    });
    await userEvent.click(await screen.findByRole("tab", { name: "Memory" }));
    expect(await screen.findByText("Prefer early returns.")).toBeInTheDocument();
    const add = screen.getByRole("form", { name: "Add an entry" });
    await userEvent.type(
      within(add).getByRole("textbox", { name: "What reviews should keep in mind" }),
      "Name tests after behaviour.",
    );
    await userEvent.click(within(add).getByRole("button", { name: "Add" }));
    expect(await screen.findByText("Name tests after behaviour.")).toBeInTheDocument();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    await userEvent.click(screen.getByRole("button", { name: /clear/i }));
    expect(await screen.findByText("Cleared 2 entries.")).toBeInTheDocument();
    expect(host.calls.some((c) => c.path === "/api/reviewer/memory/clear")).toBe(true);
  });

  it("renders metrics", async () => {
    const week = Date.UTC(2026, 11, 14);
    const metrics: ReviewMetrics = {
      weeks: [
        {
          start: BigInt(week),
          first_reviews: 2,
          first_review_ms: 600_000n,
          merged: 1,
          merge_ms: 7_200_000n,
          findings_raised: 4,
          findings_fixed: 3,
        },
      ],
      first_review_ms: 600_000n,
      merge_ms: 7_200_000n,
      first_reviews: 2,
      merged: 1,
      findings_raised: 4,
      findings_fixed: 3,
    };
    renderApp("/reviewer", { ...base, "GET /api/reviewer/metrics": () => json(metrics) });
    await userEvent.click(await screen.findByRole("tab", { name: "Metrics" }));
    expect(await screen.findByText("10 minutes")).toBeInTheDocument();
    expect(screen.getByText("2 hours")).toBeInTheDocument();
  });
});
