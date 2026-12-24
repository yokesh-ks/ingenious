import { t } from "@/i18n";

/** One settings page: its address, its title and, for a page not built yet, what it will hold. */
export type SettingsPage = { slug: string; label: () => string; coming?: () => string };

const page = (slug: string, label: () => string, coming?: () => string): SettingsPage => ({
  slug,
  label,
  coming,
});

/** The settings pages, in sidebar order (PRD §15). */
export const SETTINGS_PAGES: SettingsPage[] = [
  page(
    "preferences",
    () => t("settings.section.preferences"),
    () => t("settings.coming.preferences"),
  ),
  page("appearance", () => t("settings.section.appearance")),
  page("notifications", () => t("settings.section.notifications")),
  page("shortcuts", () => t("settings.section.shortcuts")),
  page("providers", () => t("settings.section.providers")),
  page(
    "models",
    () => t("settings.section.models"),
    () => t("settings.coming.models"),
  ),
  page("extensions", () => t("settings.section.extensions")),
  page("skills", () => t("settings.section.skills")),
  page("plugins", () => t("settings.section.plugins")),
  page("projects", () => t("settings.section.projects")),
  page(
    "worktrees",
    () => t("settings.section.worktrees"),
    () => t("settings.coming.worktrees"),
  ),
  page("server", () => t("settings.section.server")),
  page("pairing", () => t("settings.section.pairing")),
  page("remote-control", () => t("settings.section.remoteControl")),
  page(
    "browser",
    () => t("settings.section.browser"),
    () => t("settings.coming.browser"),
  ),
  page(
    "experimental",
    () => t("settings.section.experimental"),
    () => t("settings.coming.experimental"),
  ),
  page(
    "about",
    () => t("settings.section.about"),
    () => t("settings.coming.about"),
  ),
  page(
    "bots",
    () => t("settings.section.bots"),
    () => t("settings.coming.bots"),
  ),
  page("reviewer", () => t("settings.section.reviewer")),
  page(
    "security",
    () => t("settings.section.security"),
    () => t("settings.coming.security"),
  ),
  page(
    "scheduler",
    () => t("settings.section.scheduler"),
    () => t("settings.coming.scheduler"),
  ),
  page(
    "approvals",
    () => t("settings.section.approvals"),
    () => t("settings.coming.approvals"),
  ),
  page("connected-apps", () => t("settings.section.connectedApps")),
  page("voice", () => t("settings.section.voice")),
  page("github", () => t("settings.section.github")),
  page("gitlab", () => t("settings.section.gitlab")),
  page("mcp", () => t("settings.section.mcpServers")),
  page(
    "storage",
    () => t("settings.section.storage"),
    () => t("settings.coming.storage"),
  ),
  page("local-api", () => t("settings.section.localApi")),
  page("usage", () => t("settings.section.usage")),
  page("defaults", () => t("settings.section.workSessions")),
  page("archived", () => t("settings.section.archivedSessions")),
  page("webfetch", () => t("settings.section.webfetch")),
  page("search", () => t("settings.section.search")),
  page("widgets", () => t("settings.section.widgets")),
  page("rules-memory", () => t("settings.section.rulesMemory")),
  page("backup-export", () => t("settings.section.backupExport")),
  page("diagnostics", () => t("settings.section.diagnostics")),
];

/** The page `/settings` opens: the first one that is built. */
export const DEFAULT_SETTINGS = "appearance";

export const settingsPage = (slug: string) => SETTINGS_PAGES.find((p) => p.slug === slug);

/** Pages whose title or address holds every word of the query. */
export function findPages(query: string): SettingsPage[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return SETTINGS_PAGES.filter((p) => {
    const hay = `${p.label()} ${p.slug}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}
