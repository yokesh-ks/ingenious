import type { ComponentType } from "react";
import AppearanceSection from "@/features/settings/components/AppearanceSection";
import ArchivedSessionsPage from "@/features/settings/components/ArchivedSessionsPage";
import GitHubSection from "@/features/settings/components/GitHubSection";
import McpServersSection from "@/features/settings/components/McpServersSection";
import NotificationsSection from "@/features/settings/components/NotificationsSection";
import PluginsSection from "@/features/settings/components/PluginsSection";
import ProjectsSection from "@/features/settings/components/ProjectsSection";
import ProviderKeys from "@/features/settings/components/ProviderKeys";
import ServerSection from "@/features/settings/components/ServerSection";
import SessionDefaultsForm from "@/features/settings/components/SessionDefaultsForm";
import ShortcutsSection from "@/features/settings/components/ShortcutsSection";
import SkillsSection from "@/features/settings/components/SkillsSection";
import { SETTINGS_SECTIONS, type SettingsSectionId } from "@/features/settings/settings-sections";

const PAGES: Record<SettingsSectionId, ComponentType> = {
  appearance: AppearanceSection,
  notifications: NotificationsSection,
  archived: ArchivedSessionsPage,
  providers: ProviderKeys,
  defaults: SessionDefaultsForm,
  shortcuts: ShortcutsSection,
  projects: ProjectsSection,
  skills: SkillsSection,
  mcp: McpServersSection,
  plugins: PluginsSection,
  github: GitHubSection,
  server: ServerSection,
};

/** One page of Settings (PRD §6.2 Settings). */
export default function SettingsPage({ section }: { section: SettingsSectionId }) {
  const Page = PAGES[section];
  const title = SETTINGS_SECTIONS.find((s) => s.id === section)?.label;
  return (
    <main
      className={`flex w-full flex-col gap-6 px-4 py-6 ${
        // On a wide screen the Providers list and configuration scroll separately.
        section === "providers" ? "lg:min-h-0 lg:flex-1" : ""
      }`}
    >
      {section !== "providers" && <h2 className="text-xl font-semibold">{title}</h2>}
      <Page />
    </main>
  );
}
