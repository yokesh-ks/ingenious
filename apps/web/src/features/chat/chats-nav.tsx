import { Link, useNavigate } from "@tanstack/react-router";
import { Folder, MessageSquare, Pin, Plus } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { t } from "@/i18n";
import type { ChatFolder, Session } from "@/protocol";
import { useChatFolders, useChats, useCreateChat } from "../session/api";

export type ChatGroups = {
  pinned: Session[];
  folders: Array<{ folder: ChatFolder; chats: Session[] }>;
  recent: Session[];
};

/** Sorts chats into pinned, their projects and recent; archived chats are left out. */
export function groupChats(chats: Session[], folders: ChatFolder[]): ChatGroups {
  const live = chats.filter((c) => !c.archived).toSorted((a, b) => b.updated_at - a.updated_at);
  const byFolder = new Map(folders.map((folder) => [folder.id, [] as Session[]]));
  const groups: ChatGroups = { pinned: [], folders: [], recent: [] };
  for (const chat of live) {
    if (chat.pinned) groups.pinned.push(chat);
    else if (chat.chat_folder_id && byFolder.has(chat.chat_folder_id))
      byFolder.get(chat.chat_folder_id)?.push(chat);
    else groups.recent.push(chat);
  }
  groups.folders = folders
    .toSorted((a, b) => a.name.localeCompare(b.name))
    .map((folder) => ({ folder, chats: byFolder.get(folder.id) ?? [] }));
  return groups;
}

/** The Chat page's list: a new chat button, pinned chats, chat projects and recent chats. */
export function ChatsNav({ activeId }: { activeId?: string }) {
  const chats = useChats();
  const folders = useChatFolders();
  const create = useCreateChat();
  const navigate = useNavigate();
  const startChat = (folderId?: string) =>
    create.mutate(folderId, {
      onSuccess: (chat) =>
        void navigate({ to: "/chats/$sessionId", params: { sessionId: chat.id } }),
    });
  const groups = groupChats(chats.data ?? [], folders.data ?? []);
  return (
    <nav
      aria-label={t("web.chat.nav")}
      className="flex h-full w-64 shrink-0 flex-col border-r border-line bg-surface"
    >
      <div className="p-3">
        <Button
          className="w-full justify-start gap-2"
          onClick={() => startChat()}
          disabled={create.isPending}
        >
          <Plus aria-hidden className="size-4" />
          {t("session.chatsNav.newChat")}
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        {chats.isPending ? (
          <div className="flex flex-col gap-2 px-2">
            <Skeleton className="h-6" />
            <Skeleton className="h-6" />
            <Skeleton className="h-6" />
          </div>
        ) : chats.isError ? (
          <p role="alert" className="px-2 text-sm text-fault">
            {chats.error.message}
          </p>
        ) : (
          <>
            {groups.pinned.length > 0 && (
              <Section title={t("session.chatsNav.pinned")}>
                {groups.pinned.map((chat) => (
                  <ChatLink key={chat.id} chat={chat} active={chat.id === activeId} icon={Pin} />
                ))}
              </Section>
            )}
            <Section title={t("session.chatsNav.projects")}>
              {groups.folders.length === 0 && (
                <p className="px-2 text-xs text-ink-faint">{t("session.chatsNav.noProjects")}</p>
              )}
              {groups.folders.map(({ folder, chats: inFolder }) => (
                <div key={folder.id} className="flex flex-col">
                  <div className="group flex items-center gap-2 rounded-md px-2 py-1 text-sm">
                    <Folder aria-hidden className="size-4 text-ink-muted" />
                    <span className="min-w-0 flex-1 truncate font-medium">{folder.name}</span>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                      aria-label={t("session.chatsNav.newChatIn", { name: folder.name })}
                      onClick={() => startChat(folder.id)}
                    >
                      <Plus aria-hidden className="size-3.5" />
                    </Button>
                  </div>
                  <div className="ml-4 flex flex-col border-l border-line pl-1">
                    {inFolder.map((chat) => (
                      <ChatLink key={chat.id} chat={chat} active={chat.id === activeId} />
                    ))}
                  </div>
                </div>
              ))}
            </Section>
            <Section title={t("session.chatsNav.recentChats")}>
              {groups.recent.length === 0 && (
                <p className="px-2 text-xs text-ink-faint">{t("session.chatsNav.noChatsYet")}</p>
              )}
              {groups.recent.map((chat) => (
                <ChatLink
                  key={chat.id}
                  chat={chat}
                  active={chat.id === activeId}
                  icon={MessageSquare}
                />
              ))}
            </Section>
          </>
        )}
      </div>
    </nav>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="mt-3 flex flex-col gap-0.5">
      <h2 className="px-2 pb-1 text-xs font-medium text-ink-muted">{title}</h2>
      {children}
    </section>
  );
}

function ChatLink({
  chat,
  active,
  icon: Icon,
}: {
  chat: Session;
  active: boolean;
  icon?: typeof Pin;
}) {
  return (
    <Link
      to="/chats/$sessionId"
      params={{ sessionId: chat.id }}
      aria-current={active ? "page" : undefined}
      className={
        active
          ? "flex items-center gap-2 rounded-md bg-cobalt-wash px-2 py-1 text-sm font-medium text-ink"
          : "flex items-center gap-2 rounded-md px-2 py-1 text-sm text-ink-muted hover:bg-surface-raised hover:text-ink"
      }
    >
      {Icon && <Icon aria-hidden className="size-3.5 shrink-0" />}
      <span className="min-w-0 flex-1 truncate">{chat.title || t("web.chat.untitled")}</span>
      {chat.running && <span className="size-1.5 shrink-0 animate-pulse rounded-full bg-live" />}
      {chat.awaiting_approval && (
        <span
          className="size-1.5 shrink-0 rounded-full bg-decide"
          title={t("session.sessionIndicator.waiting")}
        />
      )}
    </Link>
  );
}
