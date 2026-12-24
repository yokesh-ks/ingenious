import {
  Bot,
  CalendarClock,
  Gauge,
  GitPullRequest,
  Layers,
  type LucideIcon,
  MessageSquare,
  Settings,
  Shapes,
  Shield,
} from "lucide-react";
import type { MessageKey } from "@/i18n";

/** The nine SideRail features (PRD §6.1), in order. */
export type Section = {
  id: string;
  label: MessageKey;
  icon: LucideIcon;
  to: string;
  /** Path prefixes that belong to the section. */
  paths: string[];
};

export const SECTIONS: readonly Section[] = [
  {
    id: "chat",
    label: "layout.section.chat",
    icon: MessageSquare,
    to: "/chat",
    paths: ["/chat", "/chats", "/repositories", "/playbooks"],
  },
  { id: "work", label: "layout.section.work", icon: Layers, to: "/work", paths: ["/work"] },
  {
    id: "bots",
    label: "layout.section.bots",
    icon: Bot,
    to: "/bots",
    paths: ["/bots", "/bot-channels", "/bot-gateways"],
  },
  {
    id: "scheduled",
    label: "layout.section.scheduled",
    icon: CalendarClock,
    to: "/scheduled",
    paths: ["/scheduled"],
  },
  {
    id: "artifacts",
    label: "layout.section.artifacts",
    icon: Shapes,
    to: "/artifacts",
    paths: ["/artifacts"],
  },
  {
    id: "reviewer",
    label: "layout.section.reviewer",
    icon: GitPullRequest,
    to: "/reviewer",
    paths: ["/reviewer"],
  },
  {
    id: "security",
    label: "layout.section.security",
    icon: Shield,
    to: "/security",
    paths: ["/security"],
  },
  { id: "usage", label: "layout.section.usage", icon: Gauge, to: "/usage", paths: ["/usage"] },
  {
    id: "settings",
    label: "layout.section.settings",
    icon: Settings,
    to: "/settings",
    paths: ["/settings"],
  },
];

/** The section a path belongs to, if any. */
export function sectionOf(pathname: string): Section | undefined {
  return SECTIONS.find((s) => s.paths.some((p) => pathname === p || pathname.startsWith(`${p}/`)));
}
