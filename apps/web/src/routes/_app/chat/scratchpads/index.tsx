import { createFileRoute } from "@tanstack/react-router";
import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/chat/scratchpads/")({
  component: () => <Placeholder title={t("web.page.scratchpads")} />,
});
