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
  { id: "appearance", label: "Appearance", to: "/settings/appearance", icon: PaletteIcon },
  { id: "notifications", label: "Notifications", to: "/settings/notifications", icon: BellIcon },
  { id: "providers", label: "Providers", to: "/settings/providers", icon: KeyRoundIcon },
  { id: "defaults", label: "Session defaults", to: "/settings/defaults", icon: SlidersIcon },
  { id: "shortcuts", label: "Shortcuts", to: "/settings/shortcuts", icon: KeyboardIcon },
  { id: "projects", label: "Projects", to: "/settings/projects", icon: FolderIcon },
  { id: "skills", label: "Skills", to: "/settings/skills", icon: SparklesIcon },
  { id: "mcp", label: "MCP servers", to: "/settings/mcp", icon: PlugIcon },
  { id: "plugins", label: "Plugins", to: "/settings/plugins", icon: PuzzleIcon },
  { id: "github", label: "GitHub", to: "/settings/github", icon: GitBranchIcon },
  { id: "archived", label: "Archived Sessions", to: "/settings/archived", icon: ArchiveIcon },
  { id: "server", label: "Server", to: "/settings/server", icon: ServerIcon },
];

/** The settings page at `path`; `null` for any other path. */
export function settingsSectionForPath(path: string): SettingsSection | null {
  return SETTINGS_SECTIONS.find((section) => matchPath(section.to, path)) ?? null;
}
