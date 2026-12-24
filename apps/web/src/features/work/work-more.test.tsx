import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { summary } from "./automations-page";
import { formatMinutes, rangeOf } from "./timesheet-page";
import { flattenPages } from "./wiki-page";

const link = (n: number, title: string) => ({
  id: `w${n}`,
  number: n,
  title,
  state: "todo",
  item_type: "task",
});
const log = (id: string, minutes: number, status: string) => ({
  id,
  work_item_id: "w12",
  started_at: 1_700_000_000_000,
  minutes,
  note: `note ${id}`,
  running: false,
  status,
  reviewed_at: null,
  created_at: 1,
  updated_at: 1,
});

const page = (id: string, title: string, parent: string | null) =>
  ({
    id,
    title,
    parent_id: parent,
    body: "",
    mentions: [],
    created_at: 1,
    updated_at: 1,
  }) as never;

describe("work helpers", () => {
  it("formats minutes, weeks, wiki trees and rule summaries", () => {
    expect(formatMinutes(45)).toBe("45m");
    expect(formatMinutes(125)).toBe("2h 05m");
    const week = rangeOf(new Date(2026, 2, 5), "week");
    expect([week.from, week.to]).toEqual(["2026-03-02", "2026-03-08"]);
    expect(
      flattenPages([
        page("b", "Beta", null),
        page("c", "Child", "a"),
        page("a", "Alpha", null),
      ]).map((n) => `${n.depth}:${n.page.id}`),
    ).toEqual(["0:a", "1:c", "0:b"]);
    expect(
      summary({
        trigger: "item_created",
        conditions: [{ field: "label", value: "bug" }],
        actions: [{ kind: "set_priority", priority: "high" }],
      }),
    ).toBe("When an item is made, if Label is bug: set the priority to High");
  });
});

describe("work pages", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("totals the timesheet and runs its approval flow", async () => {
    const sheet = {
      days: ["2026-03-02", "2026-03-03"],
      rows: [
        {
          item: link(12, "Login page"),
          minutes: [90, 30],
          total_minutes: 120,
          entries: [log("l1", 90, "submitted"), log("l2", 30, "draft")],
        },
      ],
      day_totals: [90, 30],
      total_minutes: 120,
      draft: 1,
      submitted: 1,
      approved: 0,
    };
    const { host } = renderApp("/work/timesheet", {
      "GET /api/timesheet": () => sheet,
      "POST /api/timesheet/submit": () => ({ ...sheet, draft: 0, submitted: 2 }),
      "POST /api/worklogs/l1/approve": () => ({}),
    });
    const table = await screen.findByRole("table");
    const row = await within(table).findByRole("row", { name: /Login page/ });
    expect(within(row).getByText("1h 30m")).toBeInTheDocument();
    expect(within(row).getByText("2h 00m")).toBeInTheDocument();
    expect(screen.getByText("1 draft, 1 submitted, 0 approved")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Submit for approval" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/timesheet/submit")?.body).toMatchObject({
        offset: expect.any(Number),
      }),
    );
    const entries = screen.getByRole("region", { name: "Entries" });
    await userEvent.click(within(entries).getByRole("button", { name: "Approve" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/worklogs/l1/approve")).toBe(true),
    );
  });

  it("edits a wiki page and previews it", async () => {
    let pages = [
      {
        id: "p1",
        title: "Guide",
        parent_id: null,
        body: "Start with #12",
        mentions: [link(12, "Login page")],
        created_at: 1,
        updated_at: 1,
      },
    ];
    const { host } = renderApp("/work/wiki", {
      "GET /api/wiki-pages": () => pages,
      "PATCH /api/wiki-pages/p1": ({ body }) => {
        pages = [{ ...pages[0], ...(body as object), updated_at: 2 } as (typeof pages)[0]];
        return pages[0];
      },
    });
    await userEvent.click(await screen.findByRole("button", { name: "Guide" }));
    expect(screen.getByRole("region", { name: "Work items on this page" })).toHaveTextContent(
      "Login page",
    );
    const body = screen.getByRole("textbox", { name: "Page" });
    await userEvent.clear(body);
    await userEvent.type(body, "# Setup");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PATCH")?.body).toMatchObject({
        body: "# Setup",
        parent_id: null,
      }),
    );
    await userEvent.click(screen.getByRole("tab", { name: "Preview" }));
    expect(await screen.findByRole("heading", { name: "Setup" })).toBeInTheDocument();
  });

  it("charts dashboards and adds widgets", async () => {
    const dashboard = {
      id: "d1",
      name: "Team",
      widgets: [{ id: "x", kind: "count", cycle_id: null }],
    };
    const { host } = renderApp("/work/dashboards", {
      "GET /api/work-dashboards": () => [dashboard],
      "GET /api/work-analytics": () => ({
        total: 7,
        open: 3,
        by_state: [],
        by_priority: [],
        trend: [],
      }),
      "GET /api/work-cycles": () => [],
      "PUT /api/work-dashboards/d1": ({ body }) => ({ id: "d1", ...(body as object) }),
    });
    const team = await screen.findByRole("region", { name: "Team" });
    expect(await within(team).findByText("7")).toBeInTheDocument();
    await userEvent.click(within(team).getByRole("button", { name: "Add widget" }));
    await waitFor(() => {
      const put = host.calls.find((c) => c.method === "PUT")?.body as
        | { widgets: unknown[] }
        | undefined;
      expect(put?.widgets).toHaveLength(2);
    });
  });

  it("lists, edits, switches and uses automations", async () => {
    const rule = {
      id: "r1",
      name: "Bugs are urgent",
      enabled: true,
      trigger: "item_created",
      conditions: [{ field: "label", value: "bug" }],
      actions: [{ kind: "set_priority", priority: "urgent" }],
      created_at: 1,
    };
    const template = {
      id: "t1",
      name: "Bug report",
      title: "Bug:",
      description: "",
      priority: "high",
      labels: [],
      item_type: "task",
      created_at: 1,
    };
    const { host } = renderApp("/work/automations", {
      "GET /api/work-automations": () => [rule],
      "GET /api/work-automations/runs": () => [
        {
          id: 1,
          automation_id: "r1",
          automation_name: "Bugs are urgent",
          work_item_id: "w1",
          at: Date.now(),
          archived_sessions: 2,
          error: null,
        },
      ],
      "GET /api/work-templates": () => [template],
      "PUT /api/work-automations/r1": ({ body }) => ({ ...rule, ...(body as object) }),
      "POST /api/work-templates/t1/items": () => ({ id: "w9", number: 9 }),
    });
    const rules = await screen.findByRole("region", { name: "Rules" });
    await waitFor(() => expect(rules.textContent).toContain("Bugs are urgent"));
    expect(
      within(rules).getByText("When an item is made, if Label is bug: set the priority to Urgent"),
    ).toBeInTheDocument();
    await userEvent.click(within(rules).getByRole("switch"));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PUT")?.body).toMatchObject({ enabled: false }),
    );
    expect(screen.getByText("Archived 2 sessions")).toBeInTheDocument();
    await userEvent.click(within(rules).getByRole("button", { name: "Edit Bugs are urgent" }));
    const form = screen.getByRole("form", { name: "Change rule" });
    await userEvent.click(within(form).getByRole("button", { name: "Add an action" }));
    await userEvent.type(
      within(form).getAllByRole("textbox", { name: "Value" }).at(-1) as HTMLElement,
      "triage",
    );
    await userEvent.click(within(form).getByRole("button", { name: "Save rule" }));
    await waitFor(() => {
      const puts = host.calls.filter((c) => c.method === "PUT");
      expect(puts.at(-1)?.body).toMatchObject({
        actions: [
          { kind: "set_priority", priority: "urgent" },
          { kind: "add_label", label: "triage" },
        ],
      });
    });
    await userEvent.click(screen.getByRole("button", { name: "New item" }));
    expect(await screen.findByText("Made item #9")).toBeInTheDocument();
  });

  it("manages customers in the data table", async () => {
    const { host } = renderApp("/work/customers", {
      "GET /api/customers": () => [
        {
          id: "c1",
          name: "Acme",
          email: "a@acme.test",
          company: "Acme Inc",
          notes: "",
          item_count: 3,
          created_at: 1,
          updated_at: 1,
        },
      ],
      "POST /api/customers": ({ body }) => ({
        id: "c2",
        item_count: 0,
        created_at: 1,
        updated_at: 1,
        ...(body as object),
      }),
    });
    const table = await screen.findByRole("table");
    expect(await within(table).findByText("3 work items")).toBeInTheDocument();
    await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "Globex");
    await userEvent.click(screen.getByRole("button", { name: "Save customer" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/customers" && c.method === "POST")?.body,
      ).toMatchObject({
        name: "Globex",
      }),
    );
  });
});
