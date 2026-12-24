import { createFileRoute } from "@tanstack/react-router";
import { Placeholder } from "@/routes/-placeholder";

export const Route = createFileRoute("/_app/bot-gateways")({
  component: () => <Placeholder title="Bot gateways" />,
});
