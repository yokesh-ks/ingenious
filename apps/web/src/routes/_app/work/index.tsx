import { createFileRoute } from "@tanstack/react-router";
import { WorkHome } from "@/features/work/work-page";

export const Route = createFileRoute("/_app/work/")({ component: WorkHome });
