import {
  type PaginationState,
  type Row,
  type SortingState,
  flexRender,
  type ReactTable,
  type RowData,
  type TableState,
  useTable,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Search,
  Settings2,
  X,
} from "lucide-react";
import { type ReactNode, useMemo, useRef } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
import { Skeleton } from "@/components/ui/skeleton";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { number, t } from "@/i18n";
import { cn } from "@/lib/utils";
import { DataTableFacetedFilter, type FacetOption } from "./faceted-filter";
import { type DataColumn, type DataTableFeatures, dataTableFeatures } from "./features";

export type DataTableFacet = { columnId: string; title: string; options?: FacetOption[] };

/** The host does the sorting, filtering and paging; the table shows one page. */
export type HostSide = {
  rowCount: number;
  pagination: PaginationState;
  onPaginationChange: (next: PaginationState) => void;
  sorting: SortingState;
  onSortingChange: (next: SortingState) => void;
  search: string;
  onSearchChange: (next: string) => void;
};

export type DataTableProps<TData extends RowData> = {
  /** Keep this array stable (define it outside the component or memoise it). */
  columns: DataColumn<TData>[];
  data: TData[];
  getRowId?: (row: TData) => string;
  /** A search box over every column, with this placeholder. */
  searchPlaceholder?: string;
  facets?: DataTableFacet[];
  /** A checkbox column; the toolbar shows what is selected. */
  selectable?: boolean;
  /** Actions for the selected rows, shown in the toolbar. */
  selectionActions?: (rows: Row<DataTableFeatures, TData>[]) => ReactNode;
  /** Draws only the rows in view instead of paging, for long lists. */
  virtual?: boolean;
  /** The scroll height of a virtual table. */
  height?: number;
  hostSide?: HostSide;
  loading?: boolean;
  error?: ReactNode;
  empty?: ReactNode;
  onRowClick?: (row: TData) => void;
  toolbar?: ReactNode;
  pageSizes?: number[];
  label?: string;
};

const ROW_HEIGHT = 32;

type DT<TData extends RowData> = ReactTable<
  DataTableFeatures,
  TData,
  TableState<DataTableFeatures>
>;

/** The one data table every Ingenious screen uses (#744). */
export function DataTable<TData extends RowData>(props: DataTableProps<TData>) {
  const { columns, data, hostSide, selectable, virtual } = props;
  const allColumns = useMemo<DataColumn<TData>[]>(
    () => (selectable ? [selectColumn<TData>(), ...columns] : columns),
    [selectable, columns],
  );
  const table = useTable(
    {
      features: dataTableFeatures,
      columns: allColumns,
      data,
      getRowId: props.getRowId,
      globalFilterFn: "includesString",
      enableRowSelection: Boolean(selectable),
      initialState: {
        pagination: {
          pageIndex: 0,
          pageSize: virtual ? Number.MAX_SAFE_INTEGER : (props.pageSizes?.[0] ?? 25),
        },
      },
      ...(hostSide
        ? {
            manualPagination: true,
            manualSorting: true,
            manualFiltering: true,
            rowCount: hostSide.rowCount,
            state: {
              pagination: hostSide.pagination,
              sorting: hostSide.sorting,
              globalFilter: hostSide.search,
            },
            onPaginationChange: (u) =>
              hostSide.onPaginationChange(typeof u === "function" ? u(hostSide.pagination) : u),
            onSortingChange: (u) =>
              hostSide.onSortingChange(typeof u === "function" ? u(hostSide.sorting) : u),
            onGlobalFilterChange: (u) =>
              hostSide.onSearchChange(String(typeof u === "function" ? u(hostSide.search) : u)),
          }
        : {}),
    },
    (state) => state,
  );

  return (
    <div className="flex flex-col gap-3" data-slot="data-table">
      <Toolbar table={table} {...props} />
      <div className="overflow-hidden rounded-lg border border-line bg-surface">
        {virtual ? (
          <VirtualBody table={table} {...props} />
        ) : (
          <PagedBody table={table} {...props} />
        )}
      </div>
      {!virtual && <Pagination table={table} pageSizes={props.pageSizes ?? [25, 50, 100]} />}
    </div>
  );
}

type Inner<TData extends RowData> = DataTableProps<TData> & { table: DT<TData> };

function Toolbar<TData extends RowData>({
  table,
  searchPlaceholder,
  facets,
  selectionActions,
  toolbar,
}: Inner<TData>) {
  const filtered = table.state.columnFilters.length > 0 || Boolean(table.state.globalFilter);
  const selected = table.getSelectedRowModel().rows;
  const hideable = table.getAllLeafColumns().filter((c) => c.getCanHide());
  return (
    <div className="flex flex-wrap items-center gap-2">
      {searchPlaceholder !== undefined && (
        <div className="relative w-full max-w-xs">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-ink-faint" />
          <Input
            value={String(table.state.globalFilter ?? "")}
            onChange={(e) => table.setGlobalFilter(e.target.value)}
            placeholder={searchPlaceholder}
            aria-label={searchPlaceholder}
            className="h-8 pl-8"
          />
        </div>
      )}
      {facets?.map((facet) => {
        const column = table.getColumn(facet.columnId);
        return column ? (
          <DataTableFacetedFilter
            key={facet.columnId}
            column={column}
            title={facet.title}
            options={facet.options}
          />
        ) : null;
      })}
      {filtered && (
        <Button
          variant="ghost"
          size="sm"
          className="h-8"
          onClick={() => {
            table.resetColumnFilters();
            table.setGlobalFilter("");
          }}
        >
          {t("web.table.clearFilters")}
          <X />
        </Button>
      )}
      {selected.length > 0 && (
        <span className="text-sm text-ink-muted">
          {t("web.table.selected", { count: number(selected.length) })}
        </span>
      )}
      {selected.length > 0 && selectionActions?.(selected)}
      <div className="ml-auto flex items-center gap-2">
        {toolbar}
        {hideable.length > 0 && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="sm" className="h-8">
                <Settings2 />
                {t("web.table.columns")}
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuLabel>{t("web.table.showColumns")}</DropdownMenuLabel>
              <DropdownMenuSeparator />
              {hideable.map((column) => (
                <DropdownMenuCheckboxItem
                  key={column.id}
                  checked={column.getIsVisible()}
                  onCheckedChange={(on) => column.toggleVisibility(Boolean(on))}
                >
                  {typeof column.columnDef.header === "string"
                    ? column.columnDef.header
                    : column.id}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </div>
    </div>
  );
}

function Head<TData extends RowData>({ table }: { table: DT<TData> }) {
  return (
    <TableHeader className="sticky top-0 z-10 bg-surface">
      {table.getHeaderGroups().map((group) => (
        <TableRow key={group.id}>
          {group.headers.map((header) => (
            <TableHead
              key={header.id}
              colSpan={header.colSpan}
              aria-sort={
                header.column.getIsSorted() === "asc"
                  ? "ascending"
                  : header.column.getIsSorted() === "desc"
                    ? "descending"
                    : undefined
              }
            >
              {header.isPlaceholder
                ? null
                : flexRender(header.column.columnDef.header, header.getContext())}
            </TableHead>
          ))}
        </TableRow>
      ))}
    </TableHeader>
  );
}

function StateRow({ colSpan, children }: { colSpan: number; children: ReactNode }) {
  return (
    <TableRow>
      <TableCell colSpan={colSpan} className="h-24 text-center text-ink-muted">
        {children}
      </TableCell>
    </TableRow>
  );
}

function BodyRow<TData extends RowData>({
  row,
  onRowClick,
  style,
}: {
  row: Row<DataTableFeatures, TData>;
  onRowClick?: (row: TData) => void;
  style?: React.CSSProperties;
}) {
  return (
    <TableRow
      data-state={row.getIsSelected() ? "selected" : undefined}
      className={cn("h-[var(--row-height)]", onRowClick && "cursor-pointer")}
      onClick={onRowClick ? () => onRowClick(row.original) : undefined}
      style={style}
    >
      {row.getVisibleCells().map((cell) => (
        <TableCell key={cell.id} className="py-1">
          {flexRender(cell.column.columnDef.cell, cell.getContext())}
        </TableCell>
      ))}
    </TableRow>
  );
}

function statusRows<TData extends RowData>({
  table,
  loading,
  error,
  empty,
}: Inner<TData>): ReactNode {
  const span = table.getVisibleLeafColumns().length;
  if (loading)
    return Array.from({ length: 5 }, (_, i) => (
      <TableRow key={`loading-${i}`}>
        <TableCell colSpan={span}>
          <Skeleton className="h-4 w-full" />
        </TableCell>
      </TableRow>
    ));
  if (error) return <StateRow colSpan={span}>{error}</StateRow>;
  if (table.getRowModel().rows.length === 0)
    return <StateRow colSpan={span}>{empty ?? t("web.table.noResults")}</StateRow>;
  return null;
}

function PagedBody<TData extends RowData>(props: Inner<TData>) {
  const { table, onRowClick, label } = props;
  const status = statusRows(props);
  return (
    <Table aria-label={label}>
      <Head table={table} />
      <TableBody>
        {status ??
          table
            .getRowModel()
            .rows.map((row) => <BodyRow key={row.id} row={row} onRowClick={onRowClick} />)}
      </TableBody>
    </Table>
  );
}

function VirtualBody<TData extends RowData>(props: Inner<TData>) {
  const { table, onRowClick, label, height = 480 } = props;
  const scroller = useRef<HTMLDivElement>(null);
  const rows = table.getRowModel().rows;
  // oxlint-disable-next-line react/incompatible-library -- the virtualizer keeps its own state
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
    initialRect: { width: 800, height },
  });
  const items = virtualizer.getVirtualItems();
  const status = statusRows(props);
  const before = items[0]?.start ?? 0;
  const after = virtualizer.getTotalSize() - (items.at(-1)?.end ?? 0);
  return (
    <div ref={scroller} style={{ height }} className="overflow-auto">
      <Table aria-label={label} aria-rowcount={rows.length}>
        <Head table={table} />
        <TableBody>
          {status ?? (
            <>
              {before > 0 && <tr aria-hidden="true" style={{ height: before }} />}
              {items.map((item) => {
                const row = rows[item.index];
                return row ? (
                  <BodyRow
                    key={row.id}
                    row={row}
                    onRowClick={onRowClick}
                    style={{ height: ROW_HEIGHT }}
                  />
                ) : null;
              })}
              {after > 0 && <tr aria-hidden="true" style={{ height: after }} />}
            </>
          )}
        </TableBody>
      </Table>
    </div>
  );
}

function Pagination<TData extends RowData>({
  table,
  pageSizes,
}: {
  table: DT<TData>;
  pageSizes: number[];
}) {
  const { pageIndex, pageSize } = table.state.pagination;
  const total = table.getRowCount();
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 text-sm text-ink-muted">
      <span>{t("web.table.rows", { count: number(total) })}</span>
      <div className="flex items-center gap-4">
        <label className="flex items-center gap-2">
          {t("web.table.rowsPerPage")}
          <Select value={String(pageSize)} onValueChange={(v) => table.setPageSize(Number(v))}>
            <SelectTrigger size="sm" className="h-8 w-20">
              <SelectValue />
            </SelectTrigger>
            <SelectContent side="top">
              {pageSizes.map((size) => (
                <SelectItem key={size} value={String(size)}>
                  {number(size)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </label>
        <span>
          {t("web.table.page", {
            page: number(pageIndex + 1),
            pages: number(Math.max(1, table.getPageCount())),
          })}
        </span>
        <div className="flex items-center gap-1">
          <PageButton
            label={t("web.table.firstPage")}
            onClick={() => table.firstPage()}
            disabled={!table.getCanPreviousPage()}
          >
            <ChevronsLeft />
          </PageButton>
          <PageButton
            label={t("web.ui.pagination.goToPrevious")}
            onClick={() => table.previousPage()}
            disabled={!table.getCanPreviousPage()}
          >
            <ChevronLeft className="rtl:rotate-180" />
          </PageButton>
          <PageButton
            label={t("web.ui.pagination.goToNext")}
            onClick={() => table.nextPage()}
            disabled={!table.getCanNextPage()}
          >
            <ChevronRight className="rtl:rotate-180" />
          </PageButton>
          <PageButton
            label={t("web.table.lastPage")}
            onClick={() => table.lastPage()}
            disabled={!table.getCanLastPage()}
          >
            <ChevronsRight />
          </PageButton>
        </div>
      </div>
    </div>
  );
}

function PageButton({
  label,
  onClick,
  disabled,
  children,
}: {
  label: string;
  onClick: () => void;
  disabled: boolean;
  children: ReactNode;
}) {
  return (
    <Button
      variant="outline"
      size="icon"
      className="size-8"
      aria-label={label}
      onClick={onClick}
      disabled={disabled}
    >
      {children}
    </Button>
  );
}

/** The checkbox column of a selectable table. */
function selectColumn<TData extends RowData>(): DataColumn<TData> {
  return {
    id: "select",
    enableSorting: false,
    enableHiding: false,
    header: ({ table }) => (
      <Checkbox
        checked={
          table.getIsAllPageRowsSelected() || (table.getIsSomePageRowsSelected() && "indeterminate")
        }
        onCheckedChange={(on) => table.toggleAllPageRowsSelected(Boolean(on))}
        aria-label={t("web.table.selectAll")}
      />
    ),
    cell: ({ row }) => (
      <Checkbox
        checked={row.getIsSelected()}
        onCheckedChange={(on) => row.toggleSelected(Boolean(on))}
        onClick={(e) => e.stopPropagation()}
        aria-label={t("web.table.selectRow")}
      />
    ),
  };
}
