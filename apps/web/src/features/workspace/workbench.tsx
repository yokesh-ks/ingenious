import { FolderTree, GitCompare, Search, SquareTerminal } from "lucide-react";
import { useEffect, useState } from "react";
import { TerminalTabs } from "../terminal/terminal-tabs";
import { useRepository } from "../session/api";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t } from "@/i18n";
import { isMod } from "@/shell/palette";
import { Changes } from "./changes";
import { FileView } from "./file-view";
import { FileSearch } from "./search";
import { FileTree } from "./tree";

type Side = "files" | "search" | "changes";

/** The workbench's address on the host for a repository. */
export const workbenchBase = (projectId: string) =>
  `/api/projects/${encodeURIComponent(projectId)}`;

/**
 * A repository's workbench: its files, a text search and the changes down the
 * side, the open file in the middle and terminals underneath.
 */
export function Workbench({ projectId }: { projectId: string }) {
  const base = workbenchBase(projectId);
  const repository = useRepository(projectId);
  const [side, setSide] = useState<Side>("files");
  const [open, setOpen] = useState<{ path: string; line?: number } | null>(null);
  const [terminal, setTerminal] = useState(false);
  const [terminalStarted, setTerminalStarted] = useState(false);
  const toggleTerminal = () => {
    setTerminal((on) => !on);
    setTerminalStarted(true);
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isMod(e) && e.key === "`") {
        e.preventDefault();
        setTerminal((on) => !on);
        setTerminalStarted(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return (
    <section aria-label={t("workbench.label")} className="flex h-full min-h-0 flex-col">
      <header className="flex h-11 shrink-0 items-center gap-2 border-b border-line px-4">
        <h1 className="flex-1 truncate font-medium">
          {repository.data?.name ?? t("workbench.label")}
        </h1>
        {repository.data && (
          <span className="hidden truncate font-mono text-xs text-ink-faint md:inline">
            {repository.data.path}
          </span>
        )}
        <Button
          size="sm"
          variant={terminal ? "secondary" : "ghost"}
          className="gap-1.5"
          aria-pressed={terminal}
          onClick={toggleTerminal}
        >
          <SquareTerminal aria-hidden />
          {t("workspacePanel.tab.terminal")}
        </Button>
      </header>
      <div className="flex min-h-0 flex-1">
        <Tabs
          value={side}
          onValueChange={(v) => setSide(v as Side)}
          className="flex w-72 shrink-0 flex-col gap-0 border-r border-line"
        >
          <TabsList className="m-2 self-start">
            <TabsTrigger value="files" className="gap-1.5">
              <FolderTree aria-hidden className="size-3.5" />
              {t("workspace.tab.files")}
            </TabsTrigger>
            <TabsTrigger value="search" className="gap-1.5">
              <Search aria-hidden className="size-3.5" />
              {t("workspace.tab.search")}
            </TabsTrigger>
            <TabsTrigger value="changes" className="gap-1.5">
              <GitCompare aria-hidden className="size-3.5" />
              {t("workspace.tab.changes")}
            </TabsTrigger>
          </TabsList>
          <TabsContent value="files" className="flex min-h-0 flex-col border-t border-line">
            <FileTree
              base={base}
              selected={open?.path ?? null}
              onOpen={(path) => setOpen({ path })}
            />
          </TabsContent>
          <TabsContent value="search" className="flex min-h-0 flex-col border-t border-line">
            <FileSearch base={base} onOpen={(path, line) => setOpen({ path, line })} />
          </TabsContent>
          <TabsContent
            value="changes"
            className="flex min-h-0 flex-col overflow-auto border-t border-line"
          >
            <Changes base={base} />
          </TabsContent>
        </Tabs>
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex min-h-0 flex-1 flex-col">
            {open ? (
              <FileView
                key={open.path}
                base={base}
                path={open.path}
                line={open.line}
                onBack={() => setOpen(null)}
              />
            ) : (
              <p className="m-auto text-sm text-ink-muted">{t("workbench.pick")}</p>
            )}
          </div>
          {terminalStarted && (
            <div
              className={terminal ? "flex h-72 shrink-0 flex-col border-t border-line" : "hidden"}
            >
              <TerminalTabs base={base} />
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
