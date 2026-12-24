import { createFileRoute } from "@tanstack/react-router";
import { ReviewerPage } from "@/features/reviewer/reviewer-page";

export const Route = createFileRoute("/_app/reviewer")({ component: ReviewerPage });
