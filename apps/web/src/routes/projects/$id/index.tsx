import { createFileRoute, redirect } from "@tanstack/react-router";

/** Old repository links keep working. */
export const Route = createFileRoute("/projects/$id/")({
  beforeLoad: ({ params }) => {
    throw redirect({ to: "/repositories/$id", params: { id: params.id }, replace: true });
  },
});
