import { createFileRoute } from "@tanstack/react-router";
import { SecurityPage } from "@/features/security/security-page";

export const Route = createFileRoute("/_app/security/$section")({
  component: function Page() {
    const { section } = Route.useParams();
    return <SecurityPage section={section} />;
  },
});
