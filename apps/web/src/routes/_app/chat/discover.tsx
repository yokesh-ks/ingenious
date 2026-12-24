import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/chat/discover")({
  component: () => <Placeholder title="Discover" />,
});
