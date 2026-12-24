import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/gallery/")({
  component: () => <Placeholder title="Gallery" />,
});
