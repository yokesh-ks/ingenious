import { MessageSquare } from "lucide-react";
import { t } from "@/i18n";
import { SessionView } from "../session/session-view";
import { ChatsNav } from "./chats-nav";

/** The Chat page: the chats list beside the open chat, or a prompt to start one. */
export function ChatPage({ sessionId }: { sessionId?: string }) {
  return (
    <div className="flex h-full min-h-0">
      <ChatsNav activeId={sessionId} />
      {sessionId ? (
        <SessionView key={sessionId} sessionId={sessionId} />
      ) : (
        <div className="grid flex-1 place-items-center p-8">
          <div className="flex max-w-sm flex-col items-center gap-2 text-center">
            <MessageSquare aria-hidden className="size-8 text-ink-faint" />
            <h1 className="text-[length:var(--text-lg)] font-medium">{t("web.page.chat")}</h1>
            <p className="text-sm text-ink-muted">{t("web.chat.empty")}</p>
          </div>
        </div>
      )}
    </div>
  );
}
