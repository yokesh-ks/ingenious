import { useQuery } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useHost } from "@/host";
import { number, t } from "@/i18n";
import type { PdfDocument, SheetTable } from "@/protocol";
import { withQuery, workspaceKey } from "./api";

export type Preview = { kind: "pages"; office: boolean } | { kind: "table" } | { kind: "picture" };

/** How a file is shown when it is not text, by its extension; null for text. */
export function previewOf(path: string): Preview | null {
  const extension = path.split(".").at(-1)?.toLowerCase() ?? "";
  if (!path.includes(".")) return null;
  if (extension === "pdf") return { kind: "pages", office: false };
  if (["doc", "docx", "odt", "rtf", "ppt", "pptx", "odp"].includes(extension))
    return { kind: "pages", office: true };
  if (["csv", "tsv", "xlsx", "xlsm", "xlsb", "xls", "ods"].includes(extension))
    return { kind: "table" };
  if (["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg"].includes(extension))
    return { kind: "picture" };
  return null;
}

const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3];

/** The next zoom step up or down from `now`, staying at the ends. */
export function zoomStep(now: number, up: boolean): number {
  const at = ZOOMS.findIndex((z) => z >= now);
  const index = at === -1 ? ZOOMS.length - 1 : at;
  return ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, index + (up ? 1 : -1)))] ?? now;
}

function documentQuery(path: string, office: boolean): string {
  return `path=${encodeURIComponent(path)}${office ? "&office=true" : ""}`;
}

/** A file that is not text: a document's pages drawn by the host, a sheet's rows or a picture. */
export function FilePreview({
  base,
  path,
  preview,
}: {
  base: string;
  path: string;
  preview: Preview;
}) {
  const host = useHost();
  if (preview.kind === "picture") {
    return (
      <div className="grid min-h-0 flex-1 place-items-center overflow-auto bg-surface-sunken p-4">
        <img
          src={`${host.base}${withQuery(`${base}/file/raw`, "path", path)}`}
          alt={path}
          className="max-w-full"
        />
      </div>
    );
  }
  if (preview.kind === "table") return <TablePreview base={base} path={path} />;
  return <PagesPreview base={base} path={path} office={preview.office} />;
}

function PagesPreview({ base, path, office }: { base: string; path: string; office: boolean }) {
  const host = useHost();
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState(1);
  const info = useQuery({
    queryKey: workspaceKey(base, "pdf", path, office),
    queryFn: () => host.get<PdfDocument>(`${base}/file/pdf?${documentQuery(path, office)}`),
  });
  if (info.isPending) {
    return (
      <p className="p-4 text-sm text-ink-muted">
        {office ? t("workspace.preview.converting") : t("inspect.loading")}
      </p>
    );
  }
  if (info.isError) {
    return (
      <p role="alert" className="p-4 text-sm text-fault">
        {t("workspacePanel.readFailed", { error: info.error.message })}
      </p>
    );
  }
  const pages = info.data.pages.length;
  if (pages === 0)
    return <p className="p-4 text-sm text-ink-muted">{t("workspace.preview.noPages")}</p>;
  const size = info.data.pages[page - 1];
  const scale = Math.min(4, Math.max(1, Math.round(zoom * (window.devicePixelRatio || 1))));
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-1 border-b border-line px-2 py-1 text-xs">
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-label={t("workspace.preview.previousPage")}
          disabled={page <= 1}
          onClick={() => setPage((p) => p - 1)}
        >
          <ChevronLeft aria-hidden className="size-4" />
        </Button>
        <span>{t("workspace.preview.pageOf", { page: number(page), pages: number(pages) })}</span>
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-label={t("workspace.preview.nextPage")}
          disabled={page >= pages}
          onClick={() => setPage((p) => p + 1)}
        >
          <ChevronRight aria-hidden className="size-4" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="ml-auto size-7"
          aria-label={t("workspace.preview.zoomOut")}
          onClick={() => setZoom((z) => zoomStep(z, false))}
        >
          <ZoomOut aria-hidden className="size-4" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-label={t("workspace.preview.zoomIn")}
          onClick={() => setZoom((z) => zoomStep(z, true))}
        >
          <ZoomIn aria-hidden className="size-4" />
        </Button>
      </div>
      {info.data.missing_fonts.length > 0 && (
        <p className="border-b border-line px-3 py-1.5 text-xs text-ink-muted">
          {t("workspace.preview.missingFonts")} {info.data.missing_fonts.join(", ")}
        </p>
      )}
      <div className="min-h-0 flex-1 overflow-auto bg-surface-sunken p-4">
        <img
          src={`${host.base}${base}/file/pdf/page?${documentQuery(path, office)}&page=${page}&scale=${scale}`}
          alt={t("workspace.preview.pageImage", { page: number(page) })}
          width={size ? size.width * zoom : undefined}
          height={size ? size.height * zoom : undefined}
          className="mx-auto bg-white shadow-sm"
        />
      </div>
    </div>
  );
}

function TablePreview({ base, path }: { base: string; path: string }) {
  const host = useHost();
  const [sheet, setSheet] = useState<string | null>(null);
  const table = useQuery({
    queryKey: workspaceKey(base, "table", path, sheet),
    queryFn: () =>
      host.get<SheetTable>(
        `${withQuery(`${base}/file/table`, "path", path)}${sheet ? `&sheet=${encodeURIComponent(sheet)}` : ""}`,
      ),
  });
  if (table.isPending) return <p className="p-4 text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (table.isError) {
    return (
      <p role="alert" className="p-4 text-sm text-fault">
        {t("workspacePanel.readFailed", { error: table.error.message })}
      </p>
    );
  }
  // Rows and cells keep their place, which is their key: a sheet never reorders.
  const [head, ...rows] = table.data.rows.map((cells, r) => ({
    r,
    cells: cells.map((text, c) => ({ c, text })),
  }));
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {table.data.sheets.length > 1 && (
        <div className="flex gap-1 border-b border-line px-2 py-1">
          {table.data.sheets.map((name) => (
            <Button
              key={name}
              variant={name === table.data.sheet ? "secondary" : "ghost"}
              size="sm"
              className="h-7"
              onClick={() => setSheet(name)}
            >
              {name}
            </Button>
          ))}
        </div>
      )}
      {table.data.rows.length === 0 ? (
        <p className="p-4 text-sm text-ink-muted">{t("workspace.preview.emptySheet")}</p>
      ) : (
        <div className="min-h-0 flex-1 overflow-auto">
          <table
            className="w-full border-collapse text-xs"
            aria-label={t("workspace.preview.tableLabel", { sheet: table.data.sheet })}
          >
            <thead className="sticky top-0 bg-surface">
              <tr>
                {head?.cells.map((cell) => (
                  <th key={cell.c} className="border-b border-line px-2 py-1 text-left font-medium">
                    {cell.text}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.r}>
                  {row.cells.map((cell) => (
                    <td key={cell.c} className="border-b border-line px-2 py-1">
                      {cell.text}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {table.data.truncated && (
        <p className="border-t border-line px-3 py-1.5 text-xs text-ink-muted">
          {t("workspace.preview.tableCut", { rows: number(table.data.rows.length) })}
        </p>
      )}
    </div>
  );
}
