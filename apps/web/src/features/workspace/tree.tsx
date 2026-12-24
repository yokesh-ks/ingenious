import { useQueries } from "@tanstack/react-query";
import { ChevronDown, ChevronRight, File, Folder, FolderOpen } from "lucide-react";
import { useState } from "react";
import { VirtualList } from "@/components/virtual-list/virtual-list";
import { useHost } from "@/host";
import { t } from "@/i18n";
import type { DirectoryListing } from "@/protocol";
import { childPath, withQuery, workspaceKey } from "./api";

export type TreeRow =
  | { kind: "entry"; path: string; name: string; folder: boolean; depth: number; open: boolean }
  | { kind: "note"; path: string; depth: number; text: string };

/** The visible rows: each open folder's entries under it, folders first, by name. */
export function flatten(listings: Map<string, DirectoryListing>, open: Set<string>): TreeRow[] {
  const rows: TreeRow[] = [];
  const walk = (folder: string, depth: number) => {
    const listing = listings.get(folder);
    if (!listing) {
      if (folder !== "" || depth === 0)
        rows.push({ kind: "note", path: `${folder}/…`, depth, text: t("inspect.loading") });
      return;
    }
    if (listing.entries.length === 0)
      rows.push({ kind: "note", path: `${folder}/∅`, depth, text: t("workspace.tree.empty") });
    const sorted = listing.entries.toSorted(
      (a, b) =>
        Number(b.kind === "directory") - Number(a.kind === "directory") ||
        a.name.localeCompare(b.name),
    );
    for (const entry of sorted) {
      const path = childPath(folder, entry.name);
      const folderEntry = entry.kind === "directory";
      const isOpen = folderEntry && open.has(path);
      rows.push({
        kind: "entry",
        path,
        name: entry.name,
        folder: folderEntry,
        depth,
        open: isOpen,
      });
      if (isOpen) walk(path, depth + 1);
    }
    if (listing.truncated)
      rows.push({ kind: "note", path: `${folder}/+`, depth, text: t("workspace.tree.truncated") });
  };
  walk("", 0);
  return rows;
}

/** The workspace's files as a tree; folders load when opened, and the list stays fast at any size. */
export function FileTree({
  base,
  selected,
  onOpen,
}: {
  base: string;
  selected: string | null;
  onOpen: (path: string) => void;
}) {
  const host = useHost();
  const [open, setOpen] = useState<Set<string>>(new Set());
  const folders = ["", ...open];
  const results = useQueries({
    queries: folders.map((folder) => ({
      queryKey: workspaceKey(base, "directory", folder),
      queryFn: () => host.get<DirectoryListing>(withQuery(`${base}/directory`, "path", folder)),
    })),
  });
  const listings = new Map<string, DirectoryListing>();
  results.forEach((result, i) => {
    const folder = folders[i];
    if (result.data && folder !== undefined) listings.set(folder, result.data);
  });
  const error = results.find((r) => r.error)?.error;
  const rows = flatten(listings, open);
  const toggle = (path: string) =>
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(path)) {
        for (const p of next) if (p === path || p.startsWith(`${path}/`)) next.delete(p);
      } else next.add(path);
      return next;
    });
  if (error) {
    return (
      <p role="alert" className="p-3 text-sm text-fault">
        {t("workspacePanel.readFailed", { error: error.message })}
      </p>
    );
  }
  return (
    <VirtualList
      items={rows}
      className="flex-1"
      label={t("workspace.tab.files")}
      estimateSize={28}
      getKey={(row) => row.path}
      renderItem={(row) =>
        row.kind === "note" ? (
          <p
            className="px-2 py-1 text-xs text-ink-faint"
            style={{ paddingLeft: 8 + row.depth * 14 }}
          >
            {row.text}
          </p>
        ) : (
          <button
            type="button"
            aria-expanded={row.folder ? row.open : undefined}
            aria-current={row.path === selected ? "true" : undefined}
            onClick={() => (row.folder ? toggle(row.path) : onOpen(row.path))}
            className="flex h-7 w-full items-center gap-1.5 truncate px-2 text-left text-sm hover:bg-surface-raised aria-[current=true]:bg-cobalt-wash"
            style={{ paddingLeft: 8 + row.depth * 14 }}
          >
            {row.folder ? (
              row.open ? (
                <ChevronDown aria-hidden className="size-3.5 shrink-0 text-ink-faint" />
              ) : (
                <ChevronRight aria-hidden className="size-3.5 shrink-0 text-ink-faint" />
              )
            ) : (
              <span className="size-3.5 shrink-0" />
            )}
            {row.folder ? (
              row.open ? (
                <FolderOpen aria-hidden className="size-4 shrink-0 text-ink-muted" />
              ) : (
                <Folder aria-hidden className="size-4 shrink-0 text-ink-muted" />
              )
            ) : (
              <File aria-hidden className="size-4 shrink-0 text-ink-faint" />
            )}
            <span className="truncate">{row.name}</span>
          </button>
        )
      }
    />
  );
}
