import { createFileRoute } from "@tanstack/react-router";
import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/repositories/$id/")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title={t("web.page.repository")} params={params} />;
  },
});
