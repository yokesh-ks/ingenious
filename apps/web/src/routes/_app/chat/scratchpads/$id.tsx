import { createFileRoute } from "@tanstack/react-router";
import { ScratchpadPage } from "@/features/scratchpads/scratchpad-page";

export const Route = createFileRoute("/_app/chat/scratchpads/$id")({
  component: function Page() {
    const { id } = Route.useParams();
    return <ScratchpadPage id={id} />;
  },
});
