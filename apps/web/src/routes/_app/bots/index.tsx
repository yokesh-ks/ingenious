import { createFileRoute } from "@tanstack/react-router";
import { BotsRoster } from "@/features/bots/roster";

export const Route = createFileRoute("/_app/bots/")({ component: BotsRoster });
