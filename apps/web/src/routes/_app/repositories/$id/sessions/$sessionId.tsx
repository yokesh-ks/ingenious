import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/repositories/$id/sessions/$sessionId")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Session" params={params} />;
  },
});
