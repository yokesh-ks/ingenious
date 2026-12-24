import { createFileRoute } from "@tanstack/react-router";
import { ScratchpadsPage } from "@/features/scratchpads/scratchpads-page";

export const Route = createFileRoute("/_app/chat/scratchpads/")({
  component: () => <ScratchpadsPage />,
});
