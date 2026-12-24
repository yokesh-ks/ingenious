import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/work/$page")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Work" params={params} />;
  },
});
