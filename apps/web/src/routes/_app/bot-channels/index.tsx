import { createFileRoute } from "@tanstack/react-router";
import { t } from "@/i18n";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/bot-channels/")({
  component: () => <Placeholder title={t("web.page.botChannels")} />,
});
