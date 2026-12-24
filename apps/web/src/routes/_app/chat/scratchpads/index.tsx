import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/chat/scratchpads/")({
  component: () => <Placeholder title="Scratchpads" />,
});
