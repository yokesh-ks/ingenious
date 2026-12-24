import { createFileRoute } from "@tanstack/react-router";
import { SharedArtifactPage } from "@/features/shared/shared-artifact-page";

export const Route = createFileRoute("/shared/a/$token")({
  component: function Page() {
    const { token } = Route.useParams();
    return <SharedArtifactPage token={token} />;
  },
});
