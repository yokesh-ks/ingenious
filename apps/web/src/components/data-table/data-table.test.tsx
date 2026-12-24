import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DataTable } from "./data-table";
import { DataTableColumnHeader } from "./column-header";
import { dataColumns } from "./features";

type Run = { id: string; name: string; state: string; cost: number };

const col = dataColumns<Run>();
const columns = col.columns([
  col.accessor("name", {
    header: ({ column }) => <DataTableColumnHeader column={column} title="Name" />,
  }),
  col.accessor("state", { header: "State", filterFn: "oneOf" }),
  col.accessor("cost", { header: "Cost" }),
]);

const runs = (n: number): Run[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `r${i}`,
    name: `Run ${String(i).padStart(5, "0")}`,
    state: ["live", "done", "fault"][i % 3] ?? "live",
    cost: i,
  }));

const bodyRows = () => screen.getAllByRole("row").slice(1);

describe("DataTable", () => {
  it("pages, and moves between pages", async () => {
    render(<DataTable columns={columns} data={runs(60)} getRowId={(r) => r.id} />);
    expect(bodyRows()).toHaveLength(25);
    expect(screen.getByText("Page 1 of 3")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Go to the next page" }));
    expect(screen.getByText("Page 2 of 3")).toBeInTheDocument();
    expect(screen.getByText("Run 00025")).toBeInTheDocument();
  });

  it("sorts from the column header", async () => {
    render(<DataTable columns={columns} data={runs(5)} />);
    await userEvent.click(screen.getByRole("button", { name: "Name" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Sort high to low" }));
    expect(within(bodyRows()[0] as HTMLElement).getByText("Run 00004")).toBeInTheDocument();
  });

  it("searches every column and clears the search", async () => {
    render(<DataTable columns={columns} data={runs(30)} searchPlaceholder="Find a run" />);
    await userEvent.type(screen.getByRole("textbox", { name: "Find a run" }), "00007");
    expect(bodyRows()).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(bodyRows()).toHaveLength(25);
  });

  it("filters by a facet", async () => {
    render(
      <DataTable
        columns={columns}
        data={runs(9)}
        facets={[{ columnId: "state", title: "State" }]}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "State" }));
    await userEvent.click(await screen.findByRole("option", { name: /fault/ }));
    expect(bodyRows()).toHaveLength(3);
  });

  it("selects rows and shows the count", async () => {
    render(<DataTable columns={columns} data={runs(4)} selectable />);
    const boxes = screen.getAllByRole("checkbox", { name: "Select this row" });
    await userEvent.click(boxes[0] as HTMLElement);
    await userEvent.click(boxes[2] as HTMLElement);
    expect(screen.getByText("2 selected")).toBeInTheDocument();
  });

  it("draws only the rows in view of a 10,000-row virtual table", () => {
    // jsdom has no layout: give the scroller its height.
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(320);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
    render(<DataTable columns={columns} data={runs(10_000)} virtual height={320} />);
    const drawn = bodyRows().filter((row) => row.getAttribute("aria-hidden") !== "true");
    expect(drawn.length).toBeGreaterThan(5);
    expect(drawn.length).toBeLessThan(60);
    vi.restoreAllMocks();
  });

  it("shows the empty state", () => {
    render(<DataTable columns={columns} data={[]} empty="No runs yet" />);
    expect(screen.getByText("No runs yet")).toBeInTheDocument();
  });
});
