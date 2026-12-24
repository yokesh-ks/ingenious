import { createFileRoute } from "@tanstack/react-router";
import { SettingsPage } from "@/features/settings/settings-page";

export const Route = createFileRoute("/_app/settings/$section")({
  component: function Page() {
    const { section } = Route.useParams();
    return <SettingsPage section={section} />;
  },
});
