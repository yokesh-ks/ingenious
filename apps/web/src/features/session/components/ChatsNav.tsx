import { ChevronDownIcon, MessageSquarePlusIcon, PinIcon, RotateCcwIcon } from "lucide-react";
import { useState } from "react";
import { api } from "@/api/client";
import type { Session } from "@/api/types";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import {
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
} from "@/components/ui/sidebar";
import SessionRowActions from "@/features/session/components/SessionRowActions";
import {
  CHAT_LIST,
  notifySessionsChanged,
  useChats,
} from "@/features/session/hooks/use-project-sessions";
import { Link, matchPath, navigate, usePath } from "@/lib/router";

/**
 * The Work sidebar's Chat list: start a chat, pick one, and pin, rename,
 * archive or delete it (PRD §6.2 Chats). Pinned chats come first.
 */
export default function ChatsNav() {
  const { sessions: chats, archived, error: listError } = useChats();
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
          {chats && chats.length > 0 && (
            <SidebarMenuSub className="mx-0 translate-x-0 border-l-0 px-0">
              {chats.map((chat) => (
                <SidebarMenuSubItem key={chat.id}>
                  <SidebarMenuSubButton
                    asChild
                    isActive={chat.id === activeId}
                    className="translate-x-0 pl-2 group-focus-within/menu-sub-item:pr-18 group-hover/menu-sub-item:pr-18"
                  >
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
                  </SidebarMenuSubButton>
                  <SessionRowActions
                    session={chat}
                    project={null}
                    active={chat.id === activeId}
                    nextSessionId={chats.find((c) => c.id !== chat.id)?.id ?? null}
                    onError={setError}
                  />
                </SidebarMenuSubItem>
              ))}
            </SidebarMenuSub>
          )}
          {archived.length > 0 && (
            <ArchivedChats chats={archived} activeId={activeId} onError={setError} />
          )}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  );
}

/** Archived chats, folded away under their own group until restored. */
function ArchivedChats({
  chats,
  activeId,
  onError,
}: {
  chats: Session[];
  activeId: string | null;
  onError: (message: string | null) => void;
}) {
  async function restore(chat: Session) {
    onError(null);
    try {
      await api.updateSession(chat.id, { archived: false });
      notifySessionsChanged(CHAT_LIST);
    } catch (err) {
      onError((err as Error).message);
    }
  }

  return (
    <Collapsible>
      <SidebarMenuItem>
        <CollapsibleTrigger asChild>
          <SidebarMenuButton className="text-muted-foreground data-[state=closed]:[&>svg]:-rotate-90">
            <span className="truncate">Archived ({chats.length})</span>
            <ChevronDownIcon className="size-3.5! transition-transform" />
          </SidebarMenuButton>
        </CollapsibleTrigger>
        <CollapsibleContent>
          <SidebarMenuSub className="mx-0 translate-x-0 border-l-0 px-0">
            {chats.map((chat) => (
              <SidebarMenuSubItem key={chat.id}>
                <SidebarMenuSubButton
                  asChild
                  isActive={chat.id === activeId}
                  className="translate-x-0 pr-8 pl-4"
                >
                  <Link
                    to={`/chats/${chat.id}`}
                    aria-current={chat.id === activeId ? "page" : undefined}
                  >
                    <span className="truncate">{chat.title}</span>
                  </Link>
                </SidebarMenuSubButton>
                <button
                  type="button"
                  title="Restore chat"
                  aria-label={`Restore ${chat.title}`}
                  className="absolute top-1 right-1 flex size-5 items-center justify-center rounded-md text-sidebar-foreground outline-hidden ring-sidebar-ring hover:bg-sidebar-accent focus-visible:ring-2 [&>svg]:size-3.5"
                  onClick={() => restore(chat)}
                >
                  <RotateCcwIcon />
                </button>
              </SidebarMenuSubItem>
            ))}
          </SidebarMenuSub>
        </CollapsibleContent>
      </SidebarMenuItem>
    </Collapsible>
  );
}
