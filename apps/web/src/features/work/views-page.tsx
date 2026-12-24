import { Link } from "@tanstack/react-router";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { defaultDisplay, noFilters, useViewActions, useViews } from "./api";
import { WorkItems } from "./items";

/** The saved Views: each opens the items list with its filters and display. */
export function ViewsPage() {
  const views = useViews();
  const actions = useViewActions();
  if (views.isPending) {
    return (
      <p role="status" className="p-6 text-sm text-ink-muted">
        {t("work.views.reading")}
      </p>
    );
  }
  if (views.isError) {
    return (
      <p role="alert" className="p-6 text-sm text-fault">
        {t("work.views.readFailed")}
      </p>
    );
  }
  if (views.data.length === 0)
    return <p className="p-6 text-sm text-ink-muted">{t("work.views.none")}</p>;
  return (
    <ul aria-label={t("work.sidebar.views")} className="flex max-w-2xl flex-col gap-2 p-4">
      {views.data.map((view) => (
        <li
          key={view.id}
          className="flex items-center gap-2 rounded-md border border-line px-3 py-2"
        >
          <Link
            to="/work/views/$id"
            params={{ id: view.id }}
            className="flex-1 font-medium hover:underline"
          >
            {view.name}
          </Link>
          <span className="text-xs text-ink-muted">
            {view.display.layout === "board" ? t("work.views.board") : t("work.views.list")}
          </span>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("work.views.remove", { name: view.name })}
            onClick={() => actions.remove.mutate(view.id)}
          >
            <Trash2 />
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** One saved View: the items list with its filters, order and layout. */
export function ViewPage({ id }: { id: string }) {
  const views = useViews();
  const view = views.data?.find((v) => v.id === id);
  if (views.isPending) {
    return (
      <p role="status" className="p-6 text-sm text-ink-muted">
        {t("work.views.reading")}
      </p>
    );
  }
  if (!view) return <p className="p-6 text-sm text-ink-muted">{t("work.views.none")}</p>;
  return (
    <WorkItems
      key={view.id}
      view={view}
      initialFilters={{ ...noFilters(), ...view.filters }}
      initialDisplay={{ ...defaultDisplay(), ...view.display }}
    />
  );
}
