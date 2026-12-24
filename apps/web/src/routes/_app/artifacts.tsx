import { createFileRoute } from "@tanstack/react-router";
import { ArtifactsPage } from "@/features/artifacts/artifacts-page";

export const Route = createFileRoute("/_app/artifacts")({ component: ArtifactsPage });
