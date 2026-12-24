import { createFileRoute } from "@tanstack/react-router";
import { Workbench } from "@/features/workspace/workbench";

export const Route = createFileRoute("/_app/repositories/$id/")({
  component: function Page() {
    const { id } = Route.useParams();
    return <Workbench key={id} projectId={id} />;
  },
});
