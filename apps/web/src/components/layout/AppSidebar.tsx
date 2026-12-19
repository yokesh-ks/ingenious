import { Sidebar, SidebarContent, SidebarHeader, SidebarTrigger } from "@/components/ui/sidebar";
import ChatsNav from "@/features/session/components/ChatsNav";
import ProjectsNav from "@/features/session/components/ProjectsNav";
import { t } from "@/i18n";

/** Which SideRail feature the sidebar belongs to: Work lists projects, Chat lists chats. */
export type SidebarFeature = "work" | "chat";

/**
 * The Work and Chat sidebar: the feature's title, its collapse toggle and the
 * project tree (Work) or the Chat list (Chat) (PRD Part I §6.1).
 */
export default function AppSidebar({ feature }: { feature: SidebarFeature }) {
  const title = feature === "chat" ? t("layout.section.chat") : t("layout.section.work");
  return (
    <Sidebar side="left" collapsible="offcanvas" className="h-full">
      <SidebarHeader className="gap-3">
        <div className="flex items-center justify-between">
          <h2 className="text-[26px] leading-[28px] font-display font-bold">{title}</h2>
          <SidebarTrigger aria-label={t("layout.appSidebar.collapseSidebar")} />
        </div>
      </SidebarHeader>
      <SidebarContent>{feature === "chat" ? <ChatsNav /> : <ProjectsNav />}</SidebarContent>
    </Sidebar>
  );
}
