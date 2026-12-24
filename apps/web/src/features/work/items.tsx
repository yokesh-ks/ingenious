import { Plus, Save } from "lucide-react";
import { useMemo, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { dateTime, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type {
  WorkGroupBy,
  WorkItem,
  WorkItemFilters,
  WorkItemPriority,
  WorkItemState,
  WorkLayout,
  WorkOrderBy,
  WorkView,
  WorkViewDisplay,
} from "@/protocol";
import { PRIORITIES, STATES, useItemActions, useViewActions, useWorkItems } from "./api";
import { ItemPanel } from "./item-panel";
import { numberLabel, priorityLabel, priorityTone, stateLabel, stateTone } from "./labels";

const ORDERS: Array<[WorkOrderBy, () => string]> = [
  ["updated", () => t("work.views.orderUpdated")],
  ["created", () => t("work.views.orderCreated")],
  ["priority", () => t("work.views.orderPriority")],
  ["due_date", () => t("work.views.orderDueDate")],
  ["number", () => t("work.views.orderNumber")],
];

const columns = dataColumns<WorkItem>();
const columnList = [
  columns.accessor((item) => Number(item.number), {
    id: "number",
    header: t("work.column.number"),
    cell: (c) => <span className="text-ink-muted tabular-nums">{numberLabel(c.getValue())}</span>,
  }),
  columns.accessor("title", {
    header: t("work.field.title"),
    cell: (c) => <span className="block max-w-[28rem] truncate font-medium">{c.getValue()}</span>,
  }),
  columns.accessor("state", {
    header: t("work.field.state"),
    cell: (c) => (
      <Badge variant="secondary" className={stateTone[c.getValue()]}>
        {stateLabel(c.getValue())}
      </Badge>
    ),
  }),
  columns.accessor("priority", {
    header: t("work.field.priority"),
    cell: (c) => <span className={priorityTone[c.getValue()]}>{priorityLabel(c.getValue())}</span>,
  }),
  columns.accessor((item) => item.labels.join(", "), {
    id: "labels",
    header: t("work.field.labels"),
    cell: (c) => <span className="text-ink-muted">{c.getValue()}</span>,
  }),
  columns.accessor((item) => item.due_date ?? "", {
    id: "due",
    header: t("work.field.dueDate"),
  }),
  columns.accessor((item) => Number(item.updated_at), {
    id: "updated",
    header: t("work.views.orderUpdated"),
    cell: (c) => <span className="text-ink-muted">{dateTime(c.getValue())}</span>,
  }),
];

/** Board columns: the states, or the priorities when grouped by priority. */
function lanes(
  groupBy: WorkGroupBy,
): Array<{ value: string; label: string; field: "state" | "priority" }> {
  return groupBy === "priority"
    ? PRIORITIES.map((p) => ({ value: p, label: priorityLabel(p), field: "priority" }))
    : STATES.map((s) => ({ value: s, label: stateLabel(s), field: "state" }));
}

function Board({
  items,
  groupBy,
  onOpen,
  onMove,
}: {
  items: WorkItem[];
  groupBy: WorkGroupBy;
  onOpen: (item: WorkItem) => void;
  onMove: (item: WorkItem, field: "state" | "priority", value: string) => void;
}) {
  const [over, setOver] = useState<string | null>(null);
  const columnsOf = lanes(groupBy);
  return (
    <div className="flex min-h-0 flex-1 gap-3 overflow-x-auto p-4">
      {/* oxlint-disable jsx-a11y/no-noninteractive-element-interactions -- dragging cards is a pointer shortcut; each card's Move menu does the same from the keyboard */}
      {columnsOf.map((lane) => {
        const cards = items.filter((item) => item[lane.field] === lane.value);
        return (
          <section
            key={lane.value}
            aria-label={lane.label}
            onDragOver={(e) => {
              e.preventDefault();
              setOver(lane.value);
            }}
            onDragLeave={() => setOver((now) => (now === lane.value ? null : now))}
            onDrop={(e) => {
              e.preventDefault();
              setOver(null);
              const item = items.find((i) => i.id === e.dataTransfer.getData("text/plain"));
              if (item && item[lane.field] !== lane.value) onMove(item, lane.field, lane.value);
            }}
            className={cn(
              "flex w-72 shrink-0 flex-col gap-2 rounded-lg bg-surface-sunken p-2",
              over === lane.value && "ring-2 ring-cobalt",
            )}
          >
            <h3 className="flex items-center justify-between px-1 text-sm font-medium">
              {lane.label}
              <span className="text-xs text-ink-faint tabular-nums">{cards.length}</span>
            </h3>
            <ul className="flex flex-col gap-2">
              {cards.map((item) => (
                <li
                  key={item.id}
                  draggable
                  onDragStart={(e) => e.dataTransfer.setData("text/plain", item.id)}
                  className="flex flex-col gap-2 rounded-md border border-line bg-surface p-2.5 shadow-xs"
                >
                  <button
                    type="button"
                    onClick={() => onOpen(item)}
                    className="flex flex-col gap-1 text-left"
                  >
                    <span className="text-xs text-ink-faint">{numberLabel(item.number)}</span>
                    <span className="text-sm">{item.title}</span>
                  </button>
                  <div className="flex items-center gap-2">
                    <span className={cn("flex-1 text-xs", priorityTone[item.priority])}>
                      {lane.field === "state"
                        ? priorityLabel(item.priority)
                        : stateLabel(item.state)}
                    </span>
                    <Select
                      value={item[lane.field]}
                      onValueChange={(value) => onMove(item, lane.field, value)}
                    >
                      <SelectTrigger
                        size="sm"
                        aria-label={t("work.board.moveItem", { number: String(item.number) })}
                        className="h-6 w-auto gap-1 px-2 text-xs"
                      >
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        {columnsOf.map((other) => (
                          <SelectItem key={other.value} value={other.value}>
                            {other.label}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
      {/* oxlint-enable jsx-a11y/no-noninteractive-element-interactions */}
    </div>
  );
}

/** A filter menu of checkboxes over one list of values. */
function Pick<T extends string>({
  title,
  values,
  picked,
  label,
  onChange,
}: {
  title: string;
  values: T[];
  picked: T[];
  label: (value: T) => string;
  onChange: (next: T[]) => void;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          className={cn("border-dashed", picked.length > 0 && "border-solid")}
        >
          {title}
          {picked.length > 0 && <Badge variant="secondary">{picked.length}</Badge>}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuLabel>{title}</DropdownMenuLabel>
        <DropdownMenuSeparator />
        {values.map((value) => (
          <DropdownMenuCheckboxItem
            key={value}
            checked={picked.includes(value)}
            onCheckedChange={(on) =>
              onChange(on ? [...picked, value] : picked.filter((v) => v !== value))
            }
          >
            {label(value)}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * The work items list or board, with filters, order and grouping. Opened
 * from a saved View, its filters and display start from the View and can
 * be saved back to it; otherwise they can be saved as a new View.
 */
export function WorkItems({
  initialFilters,
  initialDisplay,
  view,
}: {
  initialFilters: WorkItemFilters;
  initialDisplay: WorkViewDisplay;
  view?: WorkView;
}) {
  const [filters, setFilters] = useState(initialFilters);
  const [display, setDisplay] = useState(initialDisplay);
  const [search, setSearch] = useState(initialFilters.search ?? "");
  const [title, setTitle] = useState("");
  const [viewName, setViewName] = useState("");
  const [openId, setOpenId] = useState<string | null>(null);
  const query = useMemo(() => ({ ...filters, search: search.trim() || null }), [filters, search]);
  const items = useWorkItems(query, display.order_by);
  const actions = useItemActions();
  const views = useViewActions();
  const list = items.data ?? [];
  const open = list.find((i) => i.id === openId) ?? null;
  const set = <K extends keyof WorkItemFilters>(key: K, value: WorkItemFilters[K]) =>
    setFilters((now) => ({ ...now, [key]: value }));
  const create = (event: React.FormEvent) => {
    event.preventDefault();
    const text = title.trim();
    if (!text) return;
    actions.create.mutate({ title: text }, { onSuccess: () => setTitle("") });
  };
  const move = (item: WorkItem, field: "state" | "priority", value: string) =>
    actions.update.mutate({
      id: item.id,
      patch:
        field === "state"
          ? { state: value as WorkItemState }
          : { priority: value as WorkItemPriority },
    });
  const filtered = filters.states.length + filters.priorities.length > 0 || search.trim() !== "";

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <form onSubmit={create} className="flex gap-2 border-b border-line px-4 py-3">
        <Input
          aria-label={t("work.page.newPlaceholder")}
          placeholder={t("work.page.newPlaceholder")}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
        />
        <Button
          type="submit"
          className="gap-1.5"
          disabled={!title.trim() || actions.create.isPending}
        >
          <Plus aria-hidden />
          {t("work.page.create")}
        </Button>
      </form>
      <div
        role="toolbar"
        aria-label={t("work.views.controls")}
        className="flex flex-wrap items-center gap-2 border-b border-line px-4 py-2"
      >
        <Input
          type="search"
          aria-label={t("work.views.search")}
          placeholder={t("work.views.search")}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="h-8 w-56"
        />
        <Pick
          title={t("work.field.state")}
          values={STATES}
          picked={filters.states}
          label={stateLabel}
          onChange={(v) => set("states", v)}
        />
        <Pick
          title={t("work.field.priority")}
          values={PRIORITIES}
          picked={filters.priorities}
          label={priorityLabel}
          onChange={(v) => set("priorities", v)}
        />
        {filtered && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setFilters((now) => ({ ...now, states: [], priorities: [] }));
              setSearch("");
            }}
          >
            {t("work.views.clearFilters")}
          </Button>
        )}
        <div className="ml-auto flex items-center gap-2">
          <Select
            value={display.order_by}
            onValueChange={(v) => setDisplay((d) => ({ ...d, order_by: v as WorkOrderBy }))}
          >
            <SelectTrigger size="sm" aria-label={t("work.views.orderBy")} className="w-44">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {ORDERS.map(([value, label]) => (
                <SelectItem key={value} value={value}>
                  {label()}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {display.layout === "board" && (
            <Select
              value={display.group_by === "priority" ? "priority" : "state"}
              onValueChange={(v) => setDisplay((d) => ({ ...d, group_by: v as WorkGroupBy }))}
            >
              <SelectTrigger size="sm" aria-label={t("work.views.groupBy")} className="w-32">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="state">{t("work.field.state")}</SelectItem>
                <SelectItem value="priority">{t("work.field.priority")}</SelectItem>
              </SelectContent>
            </Select>
          )}
          <ToggleGroup
            type="single"
            size="sm"
            variant="outline"
            aria-label={t("work.views.layout")}
            value={display.layout}
            onValueChange={(v) => v && setDisplay((d) => ({ ...d, layout: v as WorkLayout }))}
          >
            <ToggleGroupItem value="list">{t("work.views.list")}</ToggleGroupItem>
            <ToggleGroupItem value="board">{t("work.views.board")}</ToggleGroupItem>
          </ToggleGroup>
          {view ? (
            <Button
              size="sm"
              variant="outline"
              className="gap-1.5"
              onClick={() => views.update.mutate({ id: view.id, filters: query, display })}
            >
              <Save aria-hidden />
              {t("work.views.saveInto", { name: view.name })}
            </Button>
          ) : (
            <form
              className="flex gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                const name = viewName.trim();
                if (!name) return;
                views.create.mutate(
                  { name, filters: query, display },
                  { onSuccess: () => setViewName("") },
                );
              }}
            >
              <Input
                aria-label={t("work.views.newViewName")}
                placeholder={t("work.views.newViewName")}
                value={viewName}
                onChange={(e) => setViewName(e.target.value)}
                className="h-8 w-40"
              />
              <Button
                size="sm"
                variant="outline"
                type="submit"
                disabled={!viewName.trim()}
                className="gap-1.5"
              >
                <Save aria-hidden />
                {t("work.views.saveAsView")}
              </Button>
            </form>
          )}
        </div>
      </div>
      {display.layout === "board" ? (
        items.isPending ? (
          <p role="status" className="p-6 text-sm text-ink-muted">
            {t("work.page.reading")}
          </p>
        ) : (
          <Board
            items={list}
            groupBy={display.group_by}
            onOpen={(item) => setOpenId(item.id)}
            onMove={move}
          />
        )
      ) : (
        <div className="min-h-0 flex-1 overflow-auto p-4">
          <DataTable
            data={list}
            columns={columnList}
            getRowId={(item) => item.id}
            label={t("work.page.title")}
            loading={items.isPending}
            empty={t("work.page.empty")}
            onRowClick={(item) => setOpenId(item.id)}
            pageSizes={[50, 100, 200]}
          />
        </div>
      )}
      <ItemPanel item={open} onClose={() => setOpenId(null)} />
    </div>
  );
}
