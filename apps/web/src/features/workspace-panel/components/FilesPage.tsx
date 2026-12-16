import { RefreshCwIcon } from "lucide-react";
import type { FolderSource } from "@/api/client";
import { t } from "@/i18n";
import type { WorkspaceTree as Tree } from "../hooks/use-workspace-tree";
import OpenTarget from "./OpenTarget";
import { PaneHeader, PathLabel, ToolButton } from "./pane-parts";
import WorkspaceTree from "./WorkspaceTree";

/** The Workspace files tab: the project's folder and its whole tree. */
export default function FilesPage({
  folder,
  rootPath,
  tree,
  onOpen,
}: {
  folder: FolderSource;
  rootPath: string;
  tree: Tree;
  onOpen: (path: string) => void;
}) {
  return (
    <div className="flex h-full min-h-0 min-w-0 flex-[1_1_auto] flex-col">
      <PaneHeader>
        <PathLabel path={rootPath} />
        <ToolButton
          aria-label={t("workspacePanel.filesPage.reload")}
          title={t("workspacePanel.filesPage.reload")}
          onClick={tree.reload}
        >
          <RefreshCwIcon aria-hidden />
        </ToolButton>
        <OpenTarget folder={folder} />
      </PaneHeader>
      <div className="flex min-h-0 min-w-0 flex-[1_1_auto]">
        <WorkspaceTree tree={tree} onOpen={onOpen} />
      </div>
    </div>
  );
}
