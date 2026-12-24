import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { WorkItem, WorkModule } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { parseNumber } from "./labels";

const item = (fields: Record<string, unknown> = {}) =>
  ({
    id: "w1",
    number: 12,
    title: "Fix the login page",
    description: "",
    state: "todo",
    priority: "high",
    labels: ["auth"],
    start_date: null,
    due_date: null,
    estimate: null,
    item_type: "task",
    project_id: null,
    state_id: null,
    pull_request: null,
    agent: null,
    created_at: 1,
    updated_at: 1_700_000_000_000,
    properties: {},
    customer_ids: [],
    ...fields,
  }) as unknown as WorkItem;

const second = item({
  id: "w2",
  number: 13,
  title: "Write release notes",
  state: "backlog",
  priority: "low",
});

function setup(routes: Parameters<typeof renderApp>[1] = {}, path = "/work") {
  let items = [item(), second];
  return renderApp(path, {
    "POST /api/work-items/query": ({ body }) => {
      const query = body as { filters: { states: string[]; search: string | null } };
      return items.filter(
        (i) =>
          (query.filters.states.length === 0 || query.filters.states.includes(i.state)) &&
          (!query.filters.search ||
            i.title.toLowerCase().includes(query.filters.search.toLowerCase())),
      );
    },
    "PATCH /api/work-items/w1": ({ body }) => {
      items = items.map((i) => (i.id === "w1" ? { ...i, ...(body as object) } : i));
      return items[0];
    },
    "POST /api/work-items": ({ body }) => {
      const made = item({ id: "w3", number: 14, title: (body as { title: string }).title });
      items = [...items, made];
      return made;
    },
    "GET /api/work-items/w1/relations": () => ({
      parent: null,
      children: [],
      children_done: 0,
      relations: [],
    }),
    "POST /api/work-views": ({ body }) => ({
      id: "v1",
      created_at: 1,
      updated_at: 1,
      ...(body as object),
    }),
    ...routes,
  });
}

describe("work", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("parses item numbers", () => {
    expect(parseNumber("#12")).toBe(12);
    expect(parseNumber(" 7 ")).toBe(7);
    expect(parseNumber("twelve")).toBeNull();
  });

  it("lists items, creates one and filters by state", async () => {
    const { host } = setup();
    const table = await screen.findByRole("table");
    expect(await within(table).findByText("Fix the login page")).toBeInTheDocument();
    await userEvent.type(
      screen.getByRole("textbox", { name: "New work item title" }),
      "Add dark mode{Enter}",
    );
    await waitFor(() =>
      expect(host.calls.some((c) => c.method === "POST" && c.path === "/api/work-items")).toBe(
        true,
      ),
    );
    expect(await within(table).findByText("Add dark mode")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "State" }));
    await userEvent.click(await screen.findByRole("menuitemcheckbox", { name: "Backlog" }));
    await userEvent.keyboard("{Escape}");
    await waitFor(() =>
      expect(within(table).queryByText("Fix the login page")).not.toBeInTheDocument(),
    );
    expect(within(table).getByText("Write release notes")).toBeInTheDocument();
  });

  it("moves items across the board by dragging or with the Move menu", async () => {
    const { host } = setup();
    await userEvent.click(await screen.findByRole("radio", { name: "Board" }));
    const todo = await screen.findByRole("region", { name: "To do" });
    expect(within(todo).getByText("Fix the login page")).toBeInTheDocument();
    const done = screen.getByRole("region", { name: "Done" });
    const card = within(todo).getByText("Fix the login page").closest("li") as HTMLElement;
    const data = new Map<string, string>();
    const dataTransfer = {
      setData: (k: string, v: string) => data.set(k, v),
      getData: (k: string) => data.get(k) ?? "",
    };
    fireEvent.dragStart(card, { dataTransfer });
    fireEvent.dragOver(done, { dataTransfer });
    fireEvent.drop(done, { dataTransfer });
    await waitFor(() => expect(within(done).getByText("Fix the login page")).toBeInTheDocument());
    expect(host.calls.find((c) => c.method === "PATCH")?.body).toEqual({ state: "done" });
    await userEvent.click(within(done).getByRole("combobox", { name: "Move item #12 to" }));
    await userEvent.click(await screen.findByRole("option", { name: "In progress" }));
    await waitFor(() =>
      expect(
        within(screen.getByRole("region", { name: "In progress" })).getByText("Fix the login page"),
      ).toBeInTheDocument(),
    );
  });

  it("saves the current filters as a View and opens a saved View", async () => {
    const view = {
      id: "v1",
      name: "Backlog only",
      filters: { states: ["backlog"] },
      display: { layout: "list", group_by: "none", order_by: "number", properties: [] },
      created_at: 1,
      updated_at: 1,
    };
    const { host } = setup({
      "GET /api/work-views": () => [view],
      "PATCH /api/work-views/v1": () => view,
    });
    await screen.findByRole("table");
    await userEvent.type(screen.getByRole("searchbox", { name: "Search work items" }), "login");
    await userEvent.type(screen.getByRole("textbox", { name: "New View name" }), "Login work");
    await userEvent.click(screen.getByRole("button", { name: "Save as View" }));
    await waitFor(() => {
      const saved = host.calls.find((c) => c.path === "/api/work-views" && c.method === "POST");
      const body = saved?.body as { filters: { search: string } } | undefined;
      expect(body?.filters.search).toBe("login");
    });
    await userEvent.click(screen.getByRole("link", { name: "Views" }));
    await userEvent.click(await screen.findByRole("link", { name: "Backlog only" }));
    const table = await screen.findByRole("table");
    expect(await within(table).findByText("Write release notes")).toBeInTheDocument();
    expect(within(table).queryByText("Fix the login page")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Save to Backlog only" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.method === "PATCH" && c.path === "/api/work-views/v1")).toBe(
        true,
      ),
    );
  });

  it("edits an item in its panel and moves it to Trash", async () => {
    const { host } = setup({ "DELETE /api/work-items/w1": () => undefined });
    const table = await screen.findByRole("table");
    await userEvent.click(await within(table).findByText("Fix the login page"));
    const panel = await screen.findByRole("dialog");
    const title = within(panel).getByRole("textbox", { name: "Title" });
    await userEvent.clear(title);
    await userEvent.type(title, "Fix the sign-in page");
    await userEvent.tab();
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PATCH")?.body).toEqual({
        title: "Fix the sign-in page",
      }),
    );
    expect(within(panel).getByText("No relations yet.")).toBeInTheDocument();
    await userEvent.click(within(panel).getByRole("button", { name: "Delete" }));
    await userEvent.click(await screen.findByRole("button", { name: "Delete" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.method === "DELETE" && c.path === "/api/work-items/w1")).toBe(
        true,
      ),
    );
  });

  it("moves an item between milestones", async () => {
    const link = {
      id: "w1",
      number: 12,
      title: "Fix the login page",
      state: "todo",
      item_type: "task",
    };
    const modules: WorkModule[] = [
      { id: "m1", name: "Auth", description: "", items: [link], done: 0 },
      { id: "m2", name: "Polish", description: "", items: [], done: 0 },
    ] as unknown as WorkModule[];
    const { host } = setup(
      {
        "GET /api/work-cycles": () => [],
        "GET /api/work-modules": () => modules,
        "POST /api/work-modules/m2/items": () => ({}),
        "DELETE /api/work-modules/m1/items/w1": () => undefined,
      },
      "/work/milestones",
    );
    const auth = await screen.findByRole("list", { name: "Auth" });
    await userEvent.click(within(auth).getByRole("button", { name: "Move item #12 to" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Polish" }));
    await waitFor(() => {
      expect(host.calls.find((c) => c.path === "/api/work-modules/m2/items")?.body).toEqual({
        number: 12,
      });
      expect(
        host.calls.some((c) => c.method === "DELETE" && c.path === "/api/work-modules/m1/items/w1"),
      ).toBe(true);
    });
  });

  it("restores items from Trash and empties it", async () => {
    const { host } = setup(
      {
        "GET /api/work-items/trash": () => [item()],
        "POST /api/work-items/w1/restore": () => undefined,
        "DELETE /api/work-items/trash": () => undefined,
      },
      "/work/trash",
    );
    const list = await screen.findByRole("list", { name: "Trash" });
    await userEvent.click(within(list).getByRole("button", { name: "Restore" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/work-items/w1/restore")).toBe(true),
    );
    await userEvent.click(screen.getByRole("button", { name: "Empty Trash" }));
    await userEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Empty Trash" }),
    );
    await waitFor(() =>
      expect(
        host.calls.some((c) => c.method === "DELETE" && c.path === "/api/work-items/trash"),
      ).toBe(true),
    );
  });

  it("edits a repository's workflow", async () => {
    const states = [
      { id: "s1", project_id: "p1", name: "Todo", group: "unstarted", position: 0, created_at: 1 },
      { id: "s2", project_id: "p1", name: "Doing", group: "started", position: 1, created_at: 1 },
    ];
    const { host } = setup(
      {
        "GET /api/repositories": () => [{ id: "p1", name: "app", path: "/app", last_opened_at: 1 }],
        "GET /api/repositories/p1/work-states": () => states,
        "PUT /api/repositories/p1/work-states/order": () => [states[1], states[0]],
      },
      "/work/repositories",
    );
    await userEvent.click(await screen.findByRole("button", { name: "Move Doing up" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({ ids: ["s2", "s1"] }),
    );
  });
});
