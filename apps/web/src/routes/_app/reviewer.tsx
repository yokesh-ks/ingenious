import { createFileRoute } from "@tanstack/react-router";
import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/reviewer")({
  component: () => <Placeholder title={t("web.page.reviewer")} />,
});
