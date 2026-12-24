import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/scheduled")({
  component: () => <Placeholder title="Scheduled" />,
});
