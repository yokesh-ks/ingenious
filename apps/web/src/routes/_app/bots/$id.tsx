import { createFileRoute } from "@tanstack/react-router";
import { BotPage } from "@/features/bots/bot-page";

export const Route = createFileRoute("/_app/bots/$id")({
  component: function Page() {
    const { id } = Route.useParams();
    return <BotPage key={id} id={id} />;
  },
});
