import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/shared/a/$token")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Shared artifact" params={params} />;
  },
});
