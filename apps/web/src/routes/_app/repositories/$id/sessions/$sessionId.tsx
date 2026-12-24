import { createFileRoute } from "@tanstack/react-router";
import { SessionView } from "@/features/session/session-view";

export const Route = createFileRoute("/_app/repositories/$id/sessions/$sessionId")({
  component: function Page() {
    const { sessionId } = Route.useParams();
    return (
      <div className="flex h-full min-h-0">
        <SessionView key={sessionId} sessionId={sessionId} />
      </div>
    );
  },
});
