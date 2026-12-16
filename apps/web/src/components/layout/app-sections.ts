import {
  BotIcon,
  CalendarClockIcon,
  GaugeIcon,
  GitPullRequestIcon,
  LayersIcon,
  type LucideIcon,
  MessageSquareIcon,
  SettingsIcon,
  ShapesIcon,
  ShieldIcon,
} from "lucide-react";
import { t } from "@/i18n";

export interface AppSection {
  id: string;
  label: string;
  to: string;
  icon: LucideIcon;
  /** True while the section is only a "coming soon" placeholder page. */
  comingSoon?: boolean;
}

/** The SideRail's nine features, in PRD order (PRD Part I §6.1). */
export const APP_SECTIONS: AppSection[] = [
  {
    id: "chat",
    get label() {
      return t("layout.section.chat");
    },
    to: "/chat",
    icon: MessageSquareIcon,
  },
  {
    id: "work",
    get label() {
      return t("layout.section.work");
    },
    to: "/work",
    icon: LayersIcon,
  },
  {
    id: "bots",
    get label() {
      return t("layout.section.bots");
    },
    to: "/bots",
    icon: BotIcon,
    comingSoon: true,
  },
  {
    id: "scheduled",
    get label() {
      return t("layout.section.scheduled");
    },
    to: "/scheduled",
    icon: CalendarClockIcon,
  },
  {
    id: "artifacts",
    get label() {
      return t("layout.section.artifacts");
    },
    to: "/artifacts",
    icon: ShapesIcon,
    comingSoon: true,
  },
  {
    id: "reviewer",
    get label() {
      return t("layout.section.reviewer");
    },
    to: "/reviewer",
    icon: GitPullRequestIcon,
    comingSoon: true,
  },
  {
    id: "security",
    get label() {
      return t("layout.section.security");
    },
    to: "/security",
    icon: ShieldIcon,
    comingSoon: true,
  },
  {
    id: "usage",
    get label() {
      return t("layout.section.usage");
    },
    to: "/usage",
    icon: GaugeIcon,
    comingSoon: true,
  },
  {
    id: "settings",
    get label() {
      return t("layout.section.settings");
    },
    to: "/settings",
    icon: SettingsIcon,
  },
];

function section(id: string): AppSection {
  const found = APP_SECTIONS.find((s) => s.id === id);
  if (!found) throw new Error(`unknown app section ${id}`);
  return found;
}

/** The section `path` belongs to; `null` for a path no section owns. */
export function sectionForPath(path: string): AppSection | null {
  // `/` stays the Work home so links and bookmarks from before the SideRail keep working.
  if (path === "/" || path === "/work" || path.startsWith("/projects/")) return section("work");
  if (path === "/chat" || path.startsWith("/chats/")) return section("chat");
  if (path.startsWith("/settings/")) return section("settings");
  return APP_SECTIONS.find((s) => s.to === path) ?? null;
}
