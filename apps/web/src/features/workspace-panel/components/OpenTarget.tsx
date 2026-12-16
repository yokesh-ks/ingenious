import { ArrowUpRightIcon, ChevronDownIcon, FolderOpenIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { api, type FolderSource } from "@/api/client";
import type { FileApplication, OpenApp } from "@/api/types";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { t } from "@/i18n";
import { fileManagerName } from "@/lib/platform";
import { cn } from "@/lib/utils";

/**
 * A split button that hands a file, or the project's folder when `path` is
 * absent, to another program. `prominent` is the larger form an unreadable
 * file shows in its place.
 */
export default function OpenTarget({
  folder,
  path = null,
  prominent = false,
}: {
  folder: FolderSource;
  path?: string | null;
  prominent?: boolean;
}) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const inFlight = useRef(false);
  const manager = fileManagerName();
  const isFile = path !== null;
  const primaryApp: OpenApp = isFile ? "vs_code" : "file_manager";
  const [applications, setApplications] = useState<FileApplication[]>([]);

  const loadApplications = useCallback(() => {
    if (path === null) return;
    api.fileApplications(folder, path).then(
      (found) => setApplications(found?.applications ?? []),
      () => setApplications([]),
    );
  }, [folder, path]);
  useEffect(loadApplications, [loadApplications]);

  const preferred = applications.find((a) => a.default) ?? applications[0];

  const open = (app: OpenApp, application: string | null = null) => {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    api
      .openProjectIn(folder, app, path, application)
      .catch((err: Error) => {
        const reveal = isFile && app === "file_manager";
        toast.error(
          reveal
            ? t("workspacePanel.openTarget.couldNotShowLocation")
            : t("workspacePanel.openTarget.couldNotOpen"),
          {
            description: err.message,
          },
        );
      })
      .finally(() => {
        inFlight.current = false;
        setBusy(false);
      });
  };

  const primaryLabel = preferred
    ? t("workspacePanel.openTarget.openIn", { app: preferred.name })
    : isFile
      ? t("workspacePanel.openTarget.openIn", { app: t("session.sessionRowActions.vsCode") })
      : t("workspacePanel.openTarget.openIn", { app: manager });
  const runPrimary = () => {
    if (!preferred) open(primaryApp);
    else if (preferred.default) open("default_app");
    else open("default_app", preferred.path);
  };
  const size = prominent ? "size-[18px]" : "size-[13px]";

  return (
    <DropdownMenu
      open={menuOpen}
      onOpenChange={(next) => {
        setMenuOpen(next);
        if (next) loadApplications();
      }}
    >
      <div
        className={cn(
          "inline-flex flex-none items-stretch self-center overflow-hidden border-[0.5px] border-border",
          prominent ? "h-9 rounded-lg" : "h-6 rounded",
        )}
      >
        <button
          type="button"
          disabled={busy}
          title={primaryLabel}
          aria-label={prominent ? undefined : primaryLabel}
          onClick={runPrimary}
          className={cn(
            "inline-flex items-center justify-center hover:bg-muted disabled:cursor-default",
            prominent ? "gap-1.5 px-3.5 py-1.5 text-sm" : "gap-1 px-[5px] py-[3px] text-[11px]",
          )}
        >
          {preferred?.icon ? (
            <img
              alt=""
              src={`data:image/png;base64,${preferred.icon}`}
              className={cn(size, "flex-none")}
            />
          ) : (
            <ArrowUpRightIcon aria-hidden className={size} />
          )}
          {prominent && t("common.open")}
        </button>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            disabled={busy}
            aria-label={t("workspacePanel.openTarget.moreWaysToOpen")}
            className={cn(
              "inline-flex items-center justify-center border-l-[0.5px] border-border text-muted-foreground hover:bg-muted disabled:cursor-default",
              prominent ? "px-2.5 py-1.5" : "py-[3px] pr-1 pl-[3px]",
            )}
          >
            <ChevronDownIcon aria-hidden className={prominent ? "size-3.5" : "size-2.5"} />
          </button>
        </DropdownMenuTrigger>
      </div>
      <DropdownMenuContent align="end" className="min-w-[180px] [&_[role=menuitem]]:py-[5px]">
        {isFile && applications.length > 0 ? (
          <>
            {applications.map((application) => (
              <DropdownMenuItem
                key={application.path}
                onSelect={() => open("default_app", application.path)}
              >
                {application.icon && (
                  <img
                    alt=""
                    src={`data:image/png;base64,${application.icon}`}
                    className="size-4 flex-none"
                  />
                )}
                {application === preferred
                  ? t("workspacePanel.openTarget.defaultApp", { name: application.name })
                  : application.name}
              </DropdownMenuItem>
            ))}
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={() => open("file_manager")}>
              <FolderOpenIcon aria-hidden />
              {t("workspacePanel.openTarget.showFileLocation")}
            </DropdownMenuItem>
          </>
        ) : isFile ? (
          <>
            <DropdownMenuItem onSelect={() => open("vs_code")}>
              {t("workspacePanel.openTarget.vsCodeDefault")}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => open("default_app")}>
              {t("workspacePanel.openTarget.defaultApplication")}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={() => open("file_manager")}>
              <FolderOpenIcon aria-hidden />
              {t("workspacePanel.openTarget.showFileLocation")}
            </DropdownMenuItem>
          </>
        ) : (
          <>
            <DropdownMenuItem onSelect={() => open("file_manager")}>
              {t("workspacePanel.openTarget.default", { manager })}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => open("vs_code")}>
              {t("workspacePanel.openTarget.vsCode")}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => open("terminal")}>
              {t("workspacePanel.openTarget.terminal")}
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
