import { createFileRoute } from "@tanstack/react-router";
import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";

type PairSearch = { code?: string };

export const Route = createFileRoute("/pair")({
  validateSearch: (search: Record<string, unknown>): PairSearch =>
    typeof search.code === "string" && search.code.length > 0 ? { code: search.code } : {},
  component: function Pair() {
    const { code } = Route.useSearch();
    return <Placeholder title={t("web.page.pair")} params={code ? { code } : undefined} />;
  },
});
