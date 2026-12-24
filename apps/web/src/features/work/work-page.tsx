import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";
import { defaultDisplay, noFilters } from "./api";
import { AutomationsPage } from "./automations-page";
import { BinPage } from "./bin-page";
import { CustomersPage } from "./customers-page";
import { AnalyticsPage, DashboardsPage } from "./dashboards-page";
import { MilestonesPage, PlansPage } from "./groups-page";
import { WorkItems } from "./items";
import { ViewPage, ViewsPage } from "./views-page";
import { pageLabel, WORK_PAGES, type WorkPage, WorkNav } from "./work-nav";
import { TimesheetPage } from "./timesheet-page";
import { TypesPage } from "./types-page";
import { WikiPageView } from "./wiki-page";
import { WorkflowPage } from "./workflow-page";

function Frame({ title, children }: { title?: string; children: React.ReactNode }) {
  return (
    <div className="flex h-full min-h-0 flex-col">
      {title && <h1 className="sr-only">{title}</h1>}
      <WorkNav />
      {children}
    </div>
  );
}

/** The work items, list or board. */
export function WorkHome() {
  return (
    <Frame title={t("work.page.title")}>
      <WorkItems initialFilters={noFilters()} initialDisplay={defaultDisplay()} />
    </Frame>
  );
}

function body(page: WorkPage) {
  switch (page) {
    case "views":
      return <ViewsPage />;
    case "milestones":
      return <MilestonesPage />;
    case "initiatives":
    case "releases":
      return <PlansPage kind={page} />;
    case "repositories":
      return <WorkflowPage />;
    case "archives":
      return <BinPage which="archived" />;
    case "trash":
      return <BinPage which="trash" />;
    case "types":
      return <TypesPage />;
    case "analytics":
      return <AnalyticsPage />;
    case "dashboards":
      return <DashboardsPage />;
    case "timesheet":
      return <TimesheetPage />;
    case "customers":
      return <CustomersPage />;
    case "wiki":
      return <WikiPageView />;
    case "automations":
      return <AutomationsPage />;
  }
}

/** One Work page under /work/{page}. */
export function WorkSubPage({ page }: { page: string }) {
  const known = (WORK_PAGES as readonly string[]).includes(page) ? (page as WorkPage) : null;
  return (
    <Frame title={known ? pageLabel(known) : undefined}>
      <div className="min-h-0 flex-1 overflow-auto">
        {known ? body(known) : <Placeholder title={t("web.page.work")} />}
      </div>
    </Frame>
  );
}

/** A saved View under /work/views/{id}. */
export function WorkViewPage({ id }: { id: string }) {
  return (
    <Frame title={t("work.sidebar.views")}>
      <ViewPage id={id} />
    </Frame>
  );
}
