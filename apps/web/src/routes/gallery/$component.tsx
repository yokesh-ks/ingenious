import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/gallery/$component")({
  component: function Page() {
    const params = Route.useParams();
    return <Placeholder title="Gallery" params={params} />;
  },
});
