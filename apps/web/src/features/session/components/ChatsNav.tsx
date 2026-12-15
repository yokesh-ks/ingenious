import { MessageSquarePlusIcon, PinIcon } from "lucide-react";
import { useState } from "react";
import { api } from "@/api/client";
import {
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar";
import {
  CHAT_LIST,
  notifySessionsChanged,
  useChats,
} from "@/features/session/hooks/use-project-sessions";
import { Link, matchPath, navigate, usePath } from "@/lib/router";

/** The Work sidebar's Chat list: start a chat, pick a chat (PRD §6.2 Chats). */
export default function ChatsNav() {
  const { sessions: chats, error: listError } = useChats();
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const path = usePath();
  const activeId = matchPath("/chats/:sessionId", path)?.sessionId ?? null;
  const shownError = error ?? listError;

  async function newChat() {
    setError(null);
    setCreating(true);
    try {
      const created = await api.createChat();
      notifySessionsChanged(CHAT_LIST);
      navigate(`/chats/${created.id}`);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setCreating(false);
    }
  }

  return (
    <SidebarGroup>
      <SidebarGroupLabel className="text-sm font-semibold">Chats</SidebarGroupLabel>
      <SidebarGroupAction
        type="button"
        title="New chat"
        aria-label="New chat"
        disabled={creating}
        className="disabled:opacity-50"
        onClick={newChat}
      >
        <MessageSquarePlusIcon />
      </SidebarGroupAction>
      <SidebarGroupContent>
        <SidebarMenu>
          {shownError && (
            <p role="alert" className="px-2 py-1 text-xs text-destructive">
              {shownError}
            </p>
          )}
          {chats === null && !shownError && (
            <p className="px-2 py-1 text-xs text-muted-foreground">Loading…</p>
          )}
          {chats?.length === 0 && (
            <p className="px-2 py-1 text-xs text-muted-foreground">No chats yet.</p>
          )}
          {chats?.map((chat) => (
            <SidebarMenuItem key={chat.id}>
              <SidebarMenuButton asChild isActive={chat.id === activeId}>
                <Link
                  to={`/chats/${chat.id}`}
                  aria-current={chat.id === activeId ? "page" : undefined}
                >
                  {chat.running && (
                    <span
                      role="status"
                      aria-label="Running"
                      className="size-2 shrink-0 animate-pulse rounded-full bg-primary"
                    />
                  )}
                  {chat.pinned && <PinIcon aria-label="Pinned" className="shrink-0" />}
                  <span className="truncate">{chat.title}</span>
                </Link>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  );
}
