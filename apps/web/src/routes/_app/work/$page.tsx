import { createFileRoute } from "@tanstack/react-router";
import { WorkSubPage } from "@/features/work/work-page";

export const Route = createFileRoute("/_app/work/$page")({
  component: function Page() {
    const { page } = Route.useParams();
    return <WorkSubPage page={page} />;
  },
});
