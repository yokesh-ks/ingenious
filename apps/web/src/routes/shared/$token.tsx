import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/shared/$token")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Shared session" params={params} />;
  },
});
