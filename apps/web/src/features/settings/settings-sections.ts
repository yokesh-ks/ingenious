import {
  ArchiveIcon,
  BellIcon,
  FolderIcon,
  GitBranchIcon,
  KeyboardIcon,
  KeyRoundIcon,
  type LucideIcon,
  PaletteIcon,
  PlugIcon,
  PuzzleIcon,
  ServerIcon,
  SlidersIcon,
  SparklesIcon,
} from "lucide-react";
import { t } from "@/i18n";
import { matchPath } from "@/lib/router";

export type SettingsSectionId =
  | "appearance"
  | "notifications"
  | "providers"
  | "defaults"
  | "shortcuts"
  | "projects"
  | "skills"
  | "mcp"
  | "plugins"
  | "github"
  | "archived"
  | "server";

export interface SettingsSection {
  id: SettingsSectionId;
  label: string;
  to: string;
  icon: LucideIcon;
}

/** The Settings sidebar's pages, in order (PRD §6.2 Settings). The first is
 * where Settings opens. */
export const SETTINGS_SECTIONS: SettingsSection[] = [
  {
    id: "appearance",
    get label() {
      return t("settings.section.appearance");
    },
    to: "/settings/appearance",
    icon: PaletteIcon,
  },
  {
    id: "notifications",
    get label() {
      return t("settings.section.notifications");
    },
    to: "/settings/notifications",
    icon: BellIcon,
  },
  {
    id: "providers",
    get label() {
      return t("settings.section.providers");
    },
    to: "/settings/providers",
    icon: KeyRoundIcon,
  },
  {
    id: "defaults",
    get label() {
      return t("settings.section.sessionDefaults");
    },
    to: "/settings/defaults",
    icon: SlidersIcon,
  },
  {
    id: "shortcuts",
    get label() {
      return t("settings.section.shortcuts");
    },
    to: "/settings/shortcuts",
    icon: KeyboardIcon,
  },
  {
    id: "projects",
    get label() {
      return t("settings.section.projects");
    },
    to: "/settings/projects",
    icon: FolderIcon,
  },
  {
    id: "skills",
    get label() {
      return t("settings.section.skills");
    },
    to: "/settings/skills",
    icon: SparklesIcon,
  },
  {
    id: "mcp",
    get label() {
      return t("settings.section.mcpServers");
    },
    to: "/settings/mcp",
    icon: PlugIcon,
  },
  {
    id: "plugins",
    get label() {
      return t("settings.section.plugins");
    },
    to: "/settings/plugins",
    icon: PuzzleIcon,
  },
  {
    id: "github",
    get label() {
      return t("settings.section.github");
    },
    to: "/settings/github",
    icon: GitBranchIcon,
  },
  {
    id: "archived",
    get label() {
      return t("settings.section.archivedSessions");
    },
    to: "/settings/archived",
    icon: ArchiveIcon,
  },
  {
    id: "server",
    get label() {
      return t("settings.section.server");
    },
    to: "/settings/server",
    icon: ServerIcon,
  },
];

/** The settings page at `path`; `null` for any other path. */
export function settingsSectionForPath(path: string): SettingsSection | null {
  return SETTINGS_SECTIONS.find((section) => matchPath(section.to, path)) ?? null;
}
