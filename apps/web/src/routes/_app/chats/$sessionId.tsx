import { createFileRoute } from "@tanstack/react-router";
import { ChatPage } from "@/features/chat/chat-page";

export const Route = createFileRoute("/_app/chats/$sessionId")({
  component: function Page() {
    const { sessionId } = Route.useParams();
    return <ChatPage sessionId={sessionId} />;
  },
});
