import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { BudgetStatus, UsageAccount, UsageHistory } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { worst } from "./accounts";
import { paceText } from "./board";
import { amount, share } from "./budget";
import { changeText, trend } from "./history";
import { tone } from "./labels";

const account = (fields: Partial<UsageAccount> = {}): UsageAccount => ({
  provider: "anthropic",
  provider_name: "Claude",
  kind: "subscription",
  account: "default",
  configured: true,
  report: {
    provider: "anthropic",
    account: "default",
    meters: [
      { label: "5-hour", percent: 72, resets_at: Date.now() + 3_600_000 },
      { label: "Weekly", percent: 30, resets_at: null },
    ],
    balances: [],
    requests: 12,
    tokens: 3400,
    models: [],
    fetched_at: Date.now() - 60_000,
  },
  last_error: null,
  next_poll_at: null,
  ...fields,
});

const day = (from: number, percent: number) => ({
  date: "",
  from,
  readings: 3,
  meters: [{ label: "5-hour", percent, resets_at: null }],
  balances: [],
  requests: null,
  tokens: null,
});

const history: UsageHistory[] = [
  {
    provider: "anthropic",
    provider_name: "Claude",
    account: "default",
    periods: [
      {
        kind: "today",
        from: Date.UTC(2026, 11, 24),
        to: Date.UTC(2026, 11, 25),
        readings: 4,
        complete: true,
        requests: 5,
        tokens: 900,
        balances: [],
        models: [{ model: "opus", requests: 5, tokens: 900, spent: 1.25, currency: "USD" }],
      },
    ],
    days: [day(Date.UTC(2026, 11, 23), 40), day(Date.UTC(2026, 11, 24), 72)],
  },
];

const budget = (fields: Partial<BudgetStatus> = {}): BudgetStatus => ({
  caps: { daily: 5, weekly: null, monthly: null, warn_percent: 80, at_cap: "pause" },
  lines: [
    { period: "day", cap: 5, spent: 4.5, from: 0, until: Date.now() + 3_600_000, level: "near" },
  ],
  reached: null,
  ...fields,
});

const base = {
  "GET /api/usage": () => [account()],
  "GET /api/usage/board": () => [],
  "GET /api/usage/history": () => history,
  "GET /api/usage/budget": () => budget(),
  "GET /api/usage/local": () => ({
    ram: { total: 16 * 1024 ** 3, available: 8 * 1024 ** 3 },
    gpus: [],
    runtimes: [],
    read_at: 1,
  }),
  "GET /api/stats/models": () => ({
    days: 7,
    models: [
      {
        provider: "anthropic",
        model: "opus",
        local: false,
        calls: 4,
        input: 1200,
        output: 300,
        cache_read: 0,
        cache_write: 0,
        avg_latency_ms: 900,
        avg_first_token_ms: 300,
      },
    ],
  }),
};

describe("usage", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("works out tones, trends, caps and paces", () => {
    expect([tone(10), tone(70), tone(95)]).toEqual(["fine", "watch", "near"]);
    expect(worst([account()])).toBe(72);
    expect(worst([account({ report: null })])).toBeNull();
    expect(amount(" ")).toBeNull();
    expect(amount("12.5")).toBe(12.5);
    expect(amount("-1")).toBe("bad");
    expect(share({ period: "day", cap: 4, spent: 1, from: 0, until: 0, level: "under" })).toBe(
      0.25,
    );
    expect(changeText(10, 12, "USD")).toBe("+$2.00");
    expect(changeText(3, 3, "USD")).toBe("No change");
    const { labels, rows } = trend(history[0]?.days ?? [], 7);
    expect(labels).toEqual(["5-hour"]);
    expect(rows.map((r) => r["5-hour"])).toEqual([40, 72]);
    expect(
      paceText({
        label: "x",
        percent: 50,
        resets_at: null,
        per_hour: 2.5,
        runs_out_at: null,
        burning: false,
        reset_due: false,
        reset_seen_at: null,
      }),
    ).toBe("Rising about 2.5 points an hour.");
  });

  it("shows meters per account, history charts and the model table", async () => {
    renderApp("/usage", base);
    expect(await screen.findByRole("heading", { level: 1, name: "Usage" })).toBeInTheDocument();
    expect(await screen.findAllByRole("meter", { name: "5-hour" })).not.toHaveLength(0);
    expect(screen.getByText("Getting close to a limit")).toBeInTheDocument();
    const historySection = await screen.findByRole("region", { name: "History" });
    expect(within(historySection).getByRole("table", { name: "By model" })).toBeInTheDocument();
    const models = screen.getByRole("table", { name: "Model statistics" });
    expect(await within(models).findByText("opus")).toBeInTheDocument();
  });

  it("refreshes the meters", async () => {
    const { host } = renderApp("/usage", { ...base, "POST /api/usage/refresh": () => [account()] });
    await userEvent.click(await screen.findByRole("button", { name: "Refresh" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.method === "POST" && c.path === "/api/usage/refresh")).toBe(
        true,
      ),
    );
  });

  it("saves budget caps and refuses a bad amount", async () => {
    let saved: unknown = null;
    renderApp("/usage", {
      ...base,
      "PUT /api/usage/budget": ({ body }) => {
        saved = body;
        return budget();
      },
    });
    await userEvent.click(await screen.findByRole("button", { name: "Change caps" }));
    const form = await screen.findByRole("form", { name: "Spend caps" });
    const weekly = within(form).getByRole("textbox", { name: "Weekly cap (USD)" });
    await userEvent.type(weekly, "ten");
    await userEvent.click(within(form).getByRole("button", { name: "Save caps" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("Each cap must be blank");
    await userEvent.clear(weekly);
    await userEvent.type(weekly, "20");
    await userEvent.click(within(form).getByRole("button", { name: "Save caps" }));
    await waitFor(() =>
      expect(saved).toEqual({
        daily: 5,
        weekly: 20,
        monthly: null,
        warn_percent: 80,
        at_cap: "pause",
      }),
    );
  });

  it("says when a cap pauses agents", async () => {
    renderApp("/usage", { ...base, "GET /api/usage/budget": () => budget({ reached: "day" }) });
    expect(await screen.findByText(/agents are paused until it resets/)).toBeInTheDocument();
  });
});
