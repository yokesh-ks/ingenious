import { createFileRoute } from "@tanstack/react-router";
import { Home } from "@/features/onboarding/home";

export const Route = createFileRoute("/_app/")({ component: Home });
