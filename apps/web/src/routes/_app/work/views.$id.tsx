import { createFileRoute } from "@tanstack/react-router";
import { WorkViewPage } from "@/features/work/work-page";

export const Route = createFileRoute("/_app/work/views/$id")({
  component: function Page() {
    const { id } = Route.useParams();
    return <WorkViewPage id={id} />;
  },
});
