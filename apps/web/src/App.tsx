import { PanelRightIcon } from "lucide-react";
import { useEffect } from "react";
import AppBreadcrumb from "@/components/layout/AppBreadcrumb";
import AppRail from "@/components/layout/AppRail";
import AppSidebar from "@/components/layout/AppSidebar";
import { sectionForPath } from "@/components/layout/app-sections";
import { Button } from "@/components/ui/button";
import { SidebarInset, SidebarProvider, SidebarTrigger, useSidebar } from "@/components/ui/sidebar";
import { Toaster } from "@/components/ui/sonner";
import { InboxBell } from "@/features/inbox/components/InboxBell";
import SchedulesPage from "@/features/scheduled/components/SchedulesPage";
import { SessionTabsBar } from "@/features/session/components/SessionTabs";
import SettingsSidebar from "@/features/settings/components/SettingsSidebar";
import { SETTINGS_SECTIONS, settingsSectionForPath } from "@/features/settings/settings-sections";
import SharedSessionPage from "@/features/share/components/SharedSessionPage";
import {
  useWorkspacePanelContext,
  WorkspacePanelProvider,
} from "@/features/workspace-panel/workspace-panel-context";
import { t } from "@/i18n";
import { useLocale } from "@/i18n/use-locale";
import { Link, matchPath, navigate, usePath } from "@/lib/router";
import ChatPage from "@/pages/ChatPage";
import ComingSoonPage from "@/pages/ComingSoonPage";
import EmptyMainView, { ChatHome } from "@/pages/EmptyMainView";
import ProjectPage from "@/pages/ProjectPage";
import SettingsPage from "@/pages/SettingsPage";

function Page({ path }: { path: string }) {
  if (matchPath("/", path) || matchPath("/work", path)) return <EmptyMainView />;
  if (matchPath("/chat", path)) return <ChatHome />;
  const settingsPage = settingsSectionForPath(path);
  if (settingsPage) return <SettingsPage key={settingsPage.id} section={settingsPage.id} />;
  // Replaced straight away: see `useSettingsOpensItsFirstPage`.
  if (matchPath("/settings", path)) return null;
  const section = sectionForPath(path);
  if (section?.comingSoon) return <ComingSoonPage title={section.label} />;
  if (matchPath("/scheduled", path)) return <SchedulesPage />;
  const session = matchPath("/projects/:id/sessions/:sessionId", path);
  if (session) {
    return <ProjectPage key={session.id} projectId={session.id} sessionId={session.sessionId} />;
  }
  const chat = matchPath("/chats/:sessionId", path);
  if (chat) return <ChatPage key={chat.sessionId} sessionId={chat.sessionId} />;
  const project = matchPath("/projects/:id", path);
  if (project) return <ProjectPage key={project.id} projectId={project.id} sessionId={null} />;
  return (
    <main className="px-4 py-6 text-sm text-muted-foreground">
      {t("app.pageNotFound")} <Link to="/">{t("app.goToYourProjects")}</Link>
    </main>
  );
}

/** The page header's sidebar toggle, shown once the sidebar's own toggle is out of view. */
function ReopenSidebarTrigger() {
  const { isMobile, state } = useSidebar();
  if (!isMobile && state === "expanded") return null;
  return <SidebarTrigger aria-label={t("app.openSidebar")} />;
}

/** Toggles the workspace panel; only renders when WorkspacePanel has registered itself. */
function WorkspacePanelTrigger() {
  const ctx = useWorkspacePanelContext();
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-sm"
      aria-label={t("app.toggleWorkspacePanel")}
      onClick={() => ctx?.toggleRef.current?.()}
    >
      <PanelRightIcon className="size-4" />
    </Button>
  );
}

/**
 * Keeps Cmd/Ctrl+B for whoever is being typed in (the composer, the terminal):
 * the sidebar's own shortcut listens on `window`, so stopping here shields it.
 */
function useTextFieldsKeepSidebarShortcut() {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "b" || !(event.metaKey || event.ctrlKey)) return;
      const target = event.target;
      if (target instanceof Element && target.closest("input, textarea, [contenteditable]")) {
        event.stopPropagation();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, []);
}

/** `/settings` has no page of its own: it opens the first one. */
function useSettingsOpensItsFirstPage(path: string) {
  useEffect(() => {
    if (matchPath("/settings", path)) navigate(SETTINGS_SECTIONS[0].to, { replace: true });
  }, [path]);
}

function AppShell() {
  const path = usePath();
  const sectionId = sectionForPath(path)?.id;
  const sidebarFeature = sectionId === "work" || sectionId === "chat" ? sectionId : null;
  const onSettings = sectionId === "settings";
  const onSession =
    !!matchPath("/projects/:id/sessions/:sessionId", path) ||
    !!matchPath("/chats/:sessionId", path);
  useTextFieldsKeepSidebarShortcut();
  useSettingsOpensItsFirstPage(path);

  // A shared link shows only its session, without the app around it.
  const shared = matchPath("/shared/:token", path);
  if (shared) return <SharedSessionPage key={shared.token} token={shared.token} />;

  return (
    <div className="flex h-svh flex-col bg-sidebar">
      <Toaster />
      <div className="flex min-h-0 flex-1">
        <AppRail path={path} />
        <div className="flex min-w-0 flex-1 overflow-clip bg-background">
          {/* `contain-layout` makes this box, not the viewport, anchor the fixed sidebars. */}
          <SidebarProvider
            className="h-full min-h-0 contain-layout"
            style={{ "--sidebar-width": "15.625rem" } as React.CSSProperties}
          >
            {sidebarFeature && <AppSidebar feature={sidebarFeature} />}
            {onSettings && <SettingsSidebar path={path} />}
            <WorkspacePanelProvider>
              <SidebarInset className="min-h-0 min-w-0">
                <header className="flex h-12 shrink-0 items-center gap-2 border-b px-4">
                  {(sidebarFeature || onSettings) && <ReopenSidebarTrigger />}
                  <AppBreadcrumb path={path} />
                  {onSession ? (
                    <>
                      <div className="ml-auto">
                        <SessionTabsBar />
                      </div>
                      <InboxBell />
                      <WorkspacePanelTrigger />
                    </>
                  ) : (
                    <div className="ml-auto">
                      <InboxBell />
                    </div>
                  )}
                </header>
                <div className="relative flex min-h-0 flex-1 flex-col overflow-y-auto">
                  <Page path={path} />
                </div>
              </SidebarInset>
            </WorkspacePanelProvider>
          </SidebarProvider>
        </div>
      </div>
    </div>
  );
}

/** The app, rebuilt whenever the language changes, so every label, including
 * those worked out once per component, is shown in the new language. */
export default function App() {
  const { locale } = useLocale();
  return <AppShell key={locale} />;
}
