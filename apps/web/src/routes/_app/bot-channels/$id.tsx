import { createFileRoute } from "@tanstack/react-router";
import { ChannelPage } from "@/features/bots/channels";

export const Route = createFileRoute("/_app/bot-channels/$id")({
  component: function Page() {
    const { id } = Route.useParams();
    return <ChannelPage key={id} id={id} />;
  },
});
