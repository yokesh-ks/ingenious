import { FolderTree, GitCompare, Globe, Microscope, Search, SquareTerminal } from "lucide-react";
import { useState } from "react";
import { TerminalTabs } from "../terminal/terminal-tabs";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t } from "@/i18n";
import { BrowserView } from "./browser";
import { Changes } from "./changes";
import { FileView } from "./file-view";
import { Inspect } from "./inspect";
import { FileSearch } from "./search";
import { FileTree } from "./tree";

export type WorkspaceTab = "files" | "search" | "changes" | "terminal" | "browser" | "inspect";

/**
 * The workspace panel beside a session: its files, a search of their text,
 * the uncommitted changes, the agent's browser and read-only inspectors.
 */
export function WorkspacePanel({
  base,
  sessionId,
  browser,
}: {
  base: string;
  sessionId: string;
  browser: { controlled: boolean; using: boolean };
}) {
  const [tab, setTab] = useState<WorkspaceTab>("files");
  const [open, setOpen] = useState<{ path: string; line?: number } | null>(null);
  // The terminals start the first time their tab opens, then stay while the panel does.
  const [terminals, setTerminals] = useState(false);
  const openFile = (path: string, line?: number) => {
    setOpen({ path, line });
    setTab("files");
  };
  return (
    <aside
      aria-label={t("workspace.panel.label")}
      className="flex w-[min(36rem,45%)] shrink-0 flex-col border-l border-line bg-surface"
    >
      <Tabs
        value={tab}
        onValueChange={(v) => {
          setTab(v as WorkspaceTab);
          if (v === "terminal") setTerminals(true);
        }}
        className="flex min-h-0 flex-1 flex-col gap-0"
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
          <TabsTrigger value="terminal" className="gap-1.5">
            <SquareTerminal aria-hidden className="size-3.5" />
            {t("workspacePanel.tab.terminal")}
          </TabsTrigger>
          <TabsTrigger value="browser" className="gap-1.5">
            <Globe aria-hidden className={browser.using ? "size-3.5 text-live" : "size-3.5"} />
            {t("workspacePanel.tab.browser")}
          </TabsTrigger>
          <TabsTrigger value="inspect" className="gap-1.5">
            <Microscope aria-hidden className="size-3.5" />
            {t("workspacePanel.tab.inspect")}
          </TabsTrigger>
        </TabsList>
        <TabsContent value="files" className="flex min-h-0 flex-col border-t border-line">
          {open ? (
            <FileView base={base} path={open.path} line={open.line} onBack={() => setOpen(null)} />
          ) : (
            <FileTree base={base} selected={null} onOpen={(path) => openFile(path)} />
          )}
        </TabsContent>
        <TabsContent value="search" className="flex min-h-0 flex-col border-t border-line">
          <FileSearch base={base} onOpen={openFile} />
        </TabsContent>
        <TabsContent value="changes" className="flex min-h-0 flex-col border-t border-line">
          <Changes base={base} />
        </TabsContent>
        {terminals && (
          <TabsContent
            value="terminal"
            forceMount
            hidden={tab !== "terminal"}
            className="flex min-h-0 flex-col border-t border-line"
          >
            <TerminalTabs base={base} />
          </TabsContent>
        )}
        <TabsContent value="browser" className="flex min-h-0 flex-col border-t border-line">
          <BrowserView
            sessionId={sessionId}
            controlled={browser.controlled}
            using={browser.using}
          />
        </TabsContent>
        <TabsContent value="inspect" className="flex min-h-0 flex-col border-t border-line">
          <Inspect base={base} />
        </TabsContent>
      </Tabs>
    </aside>
  );
}
