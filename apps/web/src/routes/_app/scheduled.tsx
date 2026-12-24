import { createFileRoute } from "@tanstack/react-router";
import { ScheduledPage } from "@/features/scheduled/scheduled-page";

export const Route = createFileRoute("/_app/scheduled")({ component: ScheduledPage });
