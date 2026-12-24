import { createFileRoute } from "@tanstack/react-router";
import { PlaybooksPage } from "@/features/playbooks/playbooks-page";

export const Route = createFileRoute("/_app/playbooks")({ component: PlaybooksPage });
