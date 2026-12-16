import { useState } from "react";
import { Sidebar, SidebarContent, SidebarHeader, SidebarTrigger } from "@/components/ui/sidebar";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import ChatsNav from "@/features/session/components/ChatsNav";
import ProjectsNav from "@/features/session/components/ProjectsNav";
import { t } from "@/i18n";

/** What the Work sidebar lists: projects (Code) or chats (Chat). */
export type WorkMode = "code" | "chat";

const WORK_MODE_KEY = "ingenious.work.mode";

function storedWorkMode(): WorkMode {
  try {
    return localStorage.getItem(WORK_MODE_KEY) === "chat" ? "chat" : "code";
  } catch {
    return "code";
  }
}

function storeWorkMode(mode: WorkMode) {
  try {
    localStorage.setItem(WORK_MODE_KEY, mode);
  } catch {
    // Storage is unavailable; the choice lasts until the page reloads.
  }
}

/**
 * The Work section's sidebar: the Ingenious mark, its title, its collapse toggle,
 * the Code / Chat toggle and the project tree or the Chat list.
 */
export default function AppSidebar() {
  const [mode, setMode] = useState<WorkMode>(storedWorkMode);

  function choose(next: string) {
    if (next !== "code" && next !== "chat") return;
    setMode(next);
    storeWorkMode(next);
  }

  return (
    <Sidebar side="left" collapsible="offcanvas" className="h-full">
      <SidebarHeader className="gap-3">
        <div className="flex items-center justify-between">
          <h2 className="text-[26px] leading-[28px] font-display font-bold">
            {t("layout.appSidebar.work")}
          </h2>
          <SidebarTrigger aria-label={t("layout.appSidebar.collapseSidebar")} />
        </div>
        <ToggleGroup
          type="single"
          variant="outline"
          size="sm"
          spacing={0}
          value={mode}
          onValueChange={choose}
          aria-label={t("layout.appSidebar.workMode")}
          className="w-full"
        >
          <ToggleGroupItem value="code" className="flex-1">
            {t("layout.appSidebar.code")}
          </ToggleGroupItem>
          <ToggleGroupItem value="chat" className="flex-1">
            {t("layout.appSidebar.chat")}
          </ToggleGroupItem>
        </ToggleGroup>
      </SidebarHeader>
      <SidebarContent>{mode === "chat" ? <ChatsNav /> : <ProjectsNav />}</SidebarContent>
    </Sidebar>
  );
}
