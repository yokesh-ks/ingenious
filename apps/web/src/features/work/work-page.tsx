import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";
import { defaultDisplay, noFilters } from "./api";
import { BinPage } from "./bin-page";
import { MilestonesPage, PlansPage } from "./groups-page";
import { WorkItems } from "./items";
import { ViewPage, ViewsPage } from "./views-page";
import { pageLabel, WORK_PAGES, type WorkPage, WorkNav } from "./work-nav";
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

const BUILT: ReadonlySet<WorkPage> = new Set([
  "views",
  "milestones",
  "initiatives",
  "releases",
  "repositories",
  "archives",
  "trash",
]);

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
    default:
      return <Placeholder title={pageLabel(page)} />;
  }
}

/** One Work page under /work/{page}. */
export function WorkSubPage({ page }: { page: string }) {
  const known = (WORK_PAGES as readonly string[]).includes(page) ? (page as WorkPage) : null;
  // Pages still on their placeholder carry its heading.
  const built = known !== null && BUILT.has(known);
  return (
    <Frame title={built ? pageLabel(known) : undefined}>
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
