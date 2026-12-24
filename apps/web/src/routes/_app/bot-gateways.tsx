import { createFileRoute } from "@tanstack/react-router";
import { GatewaysPage } from "@/features/bots/gateways";

export const Route = createFileRoute("/_app/bot-gateways")({ component: GatewaysPage });
