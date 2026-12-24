import { createFileRoute } from "@tanstack/react-router";
import { SharedSessionPage } from "@/features/shared/shared-session-page";

export const Route = createFileRoute("/shared/$token")({
  component: function Page() {
    const { token } = Route.useParams();
    return <SharedSessionPage token={token} />;
  },
});
