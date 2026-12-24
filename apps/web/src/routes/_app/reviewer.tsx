import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/reviewer")({
  component: () => <Placeholder title="Reviewer" />,
});
