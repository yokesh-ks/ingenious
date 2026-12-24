import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/chat/scratchpads/$id")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Scratchpad" params={params} />;
  },
});
