import { createFileRoute, redirect } from "@tanstack/react-router";

/** Old session links keep working. */
export const Route = createFileRoute("/projects/$id/sessions/$sessionId")({
  beforeLoad: ({ params }) => {
    throw redirect({
      to: "/repositories/$id/sessions/$sessionId",
      params: { id: params.id, sessionId: params.sessionId },
      replace: true,
    });
  },
});
