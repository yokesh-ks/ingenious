import {
  CalendarClockIcon,
  GitPullRequestIcon,
  GlobeIcon,
  LayersIcon,
  type LucideIcon,
  PuzzleIcon,
  SettingsIcon,
  ShapesIcon,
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

/** The global icon rail's sections, in order (PRD §6.2 App navigation). */
export const APP_SECTIONS: AppSection[] = [
  {
    id: "work",
    get label() {
      return t("layout.section.work");
    },
    to: "/",
    icon: LayersIcon,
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
    id: "scheduled",
    get label() {
      return t("layout.section.scheduled");
    },
    to: "/scheduled",
    icon: CalendarClockIcon,
  },
  {
    id: "plugins",
    get label() {
      return t("layout.section.plugins");
    },
    to: "/plugins",
    icon: PuzzleIcon,
    comingSoon: true,
  },
  {
    id: "sites",
    get label() {
      return t("layout.section.sites");
    },
    to: "/sites",
    icon: GlobeIcon,
    comingSoon: true,
  },
  {
    id: "code-review",
    get label() {
      return t("layout.section.codeReview");
    },
    to: "/code-review",
    icon: GitPullRequestIcon,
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

/** The section `path` belongs to; `null` for a path no section owns. */
export function sectionForPath(path: string): AppSection | null {
  if (path === "/" || path.startsWith("/projects/") || path.startsWith("/chats/")) {
    return APP_SECTIONS[0];
  }
  if (path.startsWith("/settings/")) {
    return APP_SECTIONS.find((section) => section.id === "settings") ?? null;
  }
  return APP_SECTIONS.find((section) => section.id !== "work" && section.to === path) ?? null;
}
