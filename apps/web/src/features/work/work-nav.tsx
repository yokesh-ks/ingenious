import { Link } from "@tanstack/react-router";
import { t } from "@/i18n";

/** The Work section's pages: items and saved Views, then the workspace pages (#758, #759). */
export const WORK_PAGES = [
  "views",
  "milestones",
  "initiatives",
  "releases",
  "repositories",
  "types",
  "analytics",
  "dashboards",
  "timesheet",
  "customers",
  "wiki",
  "automations",
  "archives",
  "trash",
] as const;
export type WorkPage = (typeof WORK_PAGES)[number];

const label: Record<WorkPage, () => string> = {
  views: () => t("work.sidebar.views"),
  milestones: () => t("work.sidebar.milestones"),
  initiatives: () => t("work.sidebar.initiatives"),
  releases: () => t("work.sidebar.releases"),
  repositories: () => t("work.workflow.label"),
  types: () => t("work.sidebar.types"),
  analytics: () => t("work.sidebar.analytics"),
  dashboards: () => t("work.sidebar.dashboards"),
  timesheet: () => t("work.sidebar.timesheet"),
  customers: () => t("work.sidebar.customers"),
  wiki: () => t("work.sidebar.wiki"),
  automations: () => t("work.sidebar.automations"),
  archives: () => t("work.sidebar.archives"),
  trash: () => t("work.sidebar.trash"),
};

export const pageLabel = (page: WorkPage) => label[page]();

const link =
  "shrink-0 rounded-md px-2.5 py-1 text-sm text-ink-muted hover:bg-surface-raised hover:text-ink data-[status=active]:bg-surface-raised data-[status=active]:font-medium data-[status=active]:text-ink";

/** The tabs across the top of every Work page. */
export function WorkNav() {
  return (
    <nav
      aria-label={t("work.sidebar.label")}
      className="flex gap-1 overflow-x-auto border-b border-line px-4 py-2"
    >
      <Link to="/work" activeOptions={{ exact: true }} className={link}>
        {t("work.page.title")}
      </Link>
      {WORK_PAGES.map((page) => (
        <Link
          key={page}
          to={page === "views" ? "/work/$page" : "/work/$page"}
          params={{ page }}
          activeOptions={{ exact: page !== "views" }}
          className={link}
        >
          {pageLabel(page)}
        </Link>
      ))}
    </nav>
  );
}
