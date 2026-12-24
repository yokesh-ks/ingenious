import { useMutation, useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useHost } from "@/host";
import { number, t } from "@/i18n";
import type {
  ContainerStatus,
  DbRows,
  DbTable,
  EnvFile,
  EnvValue,
  InspectTargets,
} from "@/protocol";
import { withQuery, workspaceKey } from "./api";

type Viewer = "env" | "sqlite" | "postgres" | "containers";
const enc = encodeURIComponent;

/** Read-only viewers for the workspace's .env files, SQLite and Postgres databases and containers. */
export function Inspect({ base }: { base: string }) {
  const host = useHost();
  const [viewer, setViewer] = useState<Viewer>("env");
  const targets = useQuery({
    queryKey: workspaceKey(base, "inspect"),
    queryFn: () => host.get<InspectTargets>(`${base}/inspect`),
  });
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-col gap-1.5 border-b border-line p-2">
        <ToggleGroup
          type="single"
          size="sm"
          value={viewer}
          onValueChange={(v) => v && setViewer(v as Viewer)}
          aria-label={t("workspacePanel.tab.inspect")}
          className="self-start"
        >
          <ToggleGroupItem value="env">{t("inspect.viewer.env")}</ToggleGroupItem>
          <ToggleGroupItem value="sqlite">{t("inspect.viewer.sqlite")}</ToggleGroupItem>
          <ToggleGroupItem value="postgres">{t("inspect.viewer.postgres")}</ToggleGroupItem>
          <ToggleGroupItem value="containers">{t("inspect.viewer.containers")}</ToggleGroupItem>
        </ToggleGroup>
        <p className="text-xs text-ink-muted">{t("inspect.readOnly")}</p>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-2">
        {viewer === "env" && (
          <EnvViewer
            base={base}
            files={targets.data?.env_files ?? []}
            loading={targets.isPending}
          />
        )}
        {viewer === "sqlite" && (
          <SqliteViewer
            base={base}
            files={targets.data?.sqlite_files ?? []}
            loading={targets.isPending}
          />
        )}
        {viewer === "postgres" && <PostgresViewer base={base} />}
        {viewer === "containers" && <Containers base={base} />}
      </div>
    </div>
  );
}

function EnvViewer({ base, files, loading }: { base: string; files: string[]; loading: boolean }) {
  const host = useHost();
  const [file, setFile] = useState<string | null>(null);
  const [shown, setShown] = useState<Record<string, string>>({});
  const chosen = file ?? files[0] ?? null;
  const env = useQuery({
    queryKey: workspaceKey(base, "env", chosen),
    queryFn: () => host.get<EnvFile>(withQuery(`${base}/inspect/env`, "file", chosen ?? "")),
    enabled: chosen !== null,
  });
  const reveal = useMutation({
    mutationFn: (key: string) =>
      host.get<EnvValue>(`${base}/inspect/env/value?file=${enc(chosen ?? "")}&key=${enc(key)}`),
    onSuccess: (value) => setShown((s) => ({ ...s, [value.key]: value.value })),
  });
  if (loading) return <p className="text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (files.length === 0) return <p className="text-sm text-ink-muted">{t("inspect.env.none")}</p>;
  return (
    <div className="flex flex-col gap-2">
      <FilePicker
        files={files}
        value={chosen}
        onChange={(f) => {
          setFile(f);
          setShown({});
        }}
      />
      {env.data?.entries.length === 0 && (
        <p className="text-sm text-ink-muted">{t("inspect.env.empty")}</p>
      )}
      <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
        {env.data?.entries.map((entry) => (
          <li key={entry.key} className="flex items-center gap-2 px-2 py-1.5 font-mono text-xs">
            <span className="shrink-0 font-medium">{entry.key}</span>
            <span className="min-w-0 flex-1 truncate text-ink-muted">
              {shown[entry.key] ?? t("inspect.env.hidden", { count: number(entry.length) })}
            </span>
            <Button
              variant="ghost"
              size="sm"
              className="h-6 px-2 text-xs"
              onClick={() =>
                shown[entry.key] !== undefined
                  ? setShown((current) => without(current, entry.key))
                  : reveal.mutate(entry.key)
              }
            >
              {shown[entry.key] !== undefined ? t("inspect.env.hide") : t("inspect.env.show")}
            </Button>
          </li>
        ))}
      </ul>
    </div>
  );
}

function without(values: Record<string, string>, key: string): Record<string, string> {
  const next = { ...values };
  delete next[key];
  return next;
}

function FilePicker({
  files,
  value,
  onChange,
}: {
  files: string[];
  value: string | null;
  onChange: (file: string) => void;
}) {
  if (files.length < 2) return null;
  return (
    <div className="flex flex-wrap gap-1">
      {files.map((file) => (
        <Button
          key={file}
          variant={file === value ? "secondary" : "ghost"}
          size="sm"
          className="h-7 font-mono text-xs"
          onClick={() => onChange(file)}
        >
          {file}
        </Button>
      ))}
    </div>
  );
}

type DbRow = { id: number; cells: Array<string | null> };
const rowColumns = dataColumns<DbRow>();

function RowsTable({ rows, onPage }: { rows: DbRows; onPage: (offset: number) => void }) {
  const data = useMemo(() => rows.rows.map((cells, i) => ({ id: rows.offset + i, cells })), [rows]);
  const columns = useMemo(
    () =>
      rows.columns.map((name, i) =>
        rowColumns.accessor((row) => row.cells[i] ?? "", { id: `${i}:${name}`, header: name }),
      ),
    [rows.columns],
  );
  return (
    <div className="flex flex-col gap-2">
      {rows.rows.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("inspect.db.noRows")}</p>
      ) : (
        <DataTable
          data={data}
          columns={columns}
          getRowId={(row) => String(row.id)}
          label={rows.table}
          pageSizes={[100]}
        />
      )}
      <div className="flex items-center gap-2 text-xs text-ink-muted">
        <span>{t("inspect.db.from", { count: number(rows.offset + 1) })}</span>
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-xs"
          disabled={rows.offset === 0}
          onClick={() => onPage(Math.max(0, rows.offset - 100))}
        >
          {t("inspect.db.previous")}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-xs"
          disabled={!rows.more}
          onClick={() => onPage(rows.offset + rows.rows.length)}
        >
          {t("inspect.db.next")}
        </Button>
      </div>
    </div>
  );
}

function TableList({
  tables,
  value,
  onChange,
}: {
  tables: DbTable[];
  value: string | null;
  onChange: (name: string) => void;
}) {
  if (tables.length === 0)
    return <p className="text-sm text-ink-muted">{t("inspect.db.noTables")}</p>;
  return (
    <div className="flex flex-wrap gap-1">
      {tables.map((table) => (
        <Button
          key={table.name}
          variant={table.name === value ? "secondary" : "ghost"}
          size="sm"
          className="h-7 gap-1 text-xs"
          onClick={() => onChange(table.name)}
        >
          {table.name}
          {table.view && <Badge variant="outline">{t("inspect.db.view")}</Badge>}
        </Button>
      ))}
    </div>
  );
}

function SqliteViewer({
  base,
  files,
  loading,
}: {
  base: string;
  files: string[];
  loading: boolean;
}) {
  const host = useHost();
  const [file, setFile] = useState<string | null>(null);
  const [table, setTable] = useState<string | null>(null);
  const [offset, setOffset] = useState(0);
  const chosen = file ?? files[0] ?? null;
  const tables = useQuery({
    queryKey: workspaceKey(base, "sqlite", chosen),
    queryFn: () => host.get<DbTable[]>(withQuery(`${base}/inspect/sqlite`, "file", chosen ?? "")),
    enabled: chosen !== null,
  });
  const rows = useQuery({
    queryKey: workspaceKey(base, "sqlite-rows", chosen, table, offset),
    queryFn: () =>
      host.get<DbRows>(
        `${base}/inspect/sqlite/rows?file=${enc(chosen ?? "")}&table=${enc(table ?? "")}&offset=${offset}`,
      ),
    enabled: chosen !== null && table !== null,
  });
  if (loading) return <p className="text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (files.length === 0)
    return <p className="text-sm text-ink-muted">{t("inspect.sqlite.none")}</p>;
  return (
    <div className="flex flex-col gap-2">
      <FilePicker
        files={files}
        value={chosen}
        onChange={(f) => {
          setFile(f);
          setTable(null);
          setOffset(0);
        }}
      />
      {tables.data && (
        <TableList
          tables={tables.data}
          value={table}
          onChange={(name) => {
            setTable(name);
            setOffset(0);
          }}
        />
      )}
      {rows.data && <RowsTable rows={rows.data} onPage={setOffset} />}
    </div>
  );
}

function PostgresViewer({ base }: { base: string }) {
  const host = useHost();
  const [url, setUrl] = useState("");
  const route = `${base}/inspect/postgres`;
  const tables = useMutation({ mutationFn: () => host.post<DbTable[]>(route, { url, offset: 0 }) });
  const rows = useMutation({
    mutationFn: ({ table, offset }: { table: string; offset: number }) =>
      host.post<DbRows>(route, { url, table, offset }),
  });
  const error = tables.error ?? rows.error;
  return (
    <div className="flex flex-col gap-2">
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (url.trim()) tables.mutate();
        }}
      >
        <Input
          type="password"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          aria-label={t("inspect.postgres.url")}
          // i18n: not translatable (a URL scheme)
          placeholder="postgres://…"
          className="font-mono text-xs"
        />
        <Button type="submit" size="sm" disabled={!url.trim() || tables.isPending}>
          {t("inspect.postgres.connect")}
        </Button>
      </form>
      <p className="text-xs text-ink-muted">{t("inspect.postgres.note")}</p>
      {error && (
        <p role="alert" className="text-xs text-fault">
          {error.message}
        </p>
      )}
      {tables.data && (
        <TableList
          tables={tables.data}
          value={rows.variables?.table ?? null}
          onChange={(table) => rows.mutate({ table, offset: 0 })}
        />
      )}
      {rows.data && rows.variables && (
        <RowsTable
          rows={rows.data}
          onPage={(offset) => rows.mutate({ table: rows.variables?.table ?? "", offset })}
        />
      )}
    </div>
  );
}

function Containers({ base }: { base: string }) {
  const host = useHost();
  const status = useQuery({
    queryKey: workspaceKey(base, "containers"),
    queryFn: () => host.get<ContainerStatus>(`${base}/inspect/containers`),
  });
  if (status.isPending) return <p className="text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (status.isError || !status.data.available) {
    return (
      <p className="text-sm text-ink-muted">
        {t("inspect.containers.unavailable", {
          reason: status.error?.message ?? status.data?.problem ?? "",
        })}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      <Button
        variant="ghost"
        size="sm"
        className="self-start"
        onClick={() => void status.refetch()}
      >
        {t("inspect.containers.refresh")}
      </Button>
      {status.data.containers.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("inspect.containers.none")}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line rounded-md border border-line text-sm">
          {status.data.containers.map((c) => (
            <li key={c.id} className="flex flex-col gap-0.5 px-2 py-1.5">
              <span className="font-medium">{c.name}</span>
              <span className="text-xs text-ink-muted">
                {c.image} · {c.status}
                {c.ports ? ` · ${c.ports}` : ""}
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
