import {
  ChevronDownIcon,
  FolderIcon,
  FolderPlusIcon,
  MessageSquarePlusIcon,
  MoreHorizontalIcon,
  PencilIcon,
  PinIcon,
  RotateCcwIcon,
  Trash2Icon,
} from "lucide-react";
import { type DragEvent, type ReactNode, useState } from "react";
import { api } from "@/api/client";
import type { ChatFolder, Session } from "@/api/types";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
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
import ChatFolderDialog from "@/features/session/components/ChatFolderDialog";
import SessionRowActions from "@/features/session/components/SessionRowActions";
import {
  notifyChatFoldersChanged,
  useChatFolders,
} from "@/features/session/hooks/use-chat-folders";
import {
  CHAT_LIST,
  notifySessionsChanged,
  useChats,
} from "@/features/session/hooks/use-project-sessions";
import { t } from "@/i18n";
import { Link, matchPath, navigate, usePath } from "@/lib/router";

const ICON_BUTTON =
  "flex size-5 items-center justify-center rounded-md text-sidebar-foreground outline-hidden hover:bg-sidebar-accent focus-visible:ring-2 ring-sidebar-ring disabled:opacity-50 [&>svg]:size-3.5";

/**
 * The Work sidebar's Chat list: start a chat, pick one, and pin, rename,
 * archive or delete it (PRD §6.2 Chats). Pinned chats come first. Chat
 * folders group chats under a shared instruction, each with its own
 * new-chat icon; chats outside any folder follow them.
 */
export default function ChatsNav() {
  const { sessions: chats, archived, error: listError } = useChats();
  const { folders, error: foldersError } = useChatFolders();
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  /** The folder whose dialog is open: `"new"` for a new one. */
  const [editing, setEditing] = useState<ChatFolder | "new" | null>(null);
  const [deleting, setDeleting] = useState<ChatFolder | null>(null);
  const path = usePath();
  const activeId = matchPath("/chats/:sessionId", path)?.sessionId ?? null;
  const shownError = error ?? listError ?? foldersError;

  async function newChat(folderId?: string) {
    setError(null);
    setCreating(true);
    try {
      const created = await api.createChat(folderId);
      notifySessionsChanged(CHAT_LIST);
      navigate(`/chats/${created.id}`);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setCreating(false);
    }
  }

  async function deleteFolder(folder: ChatFolder) {
    setError(null);
    try {
      await api.deleteChatFolder(folder.id);
      notifyChatFoldersChanged();
      notifySessionsChanged(CHAT_LIST);
    } catch (err) {
      setError((err as Error).message);
    }
  }

  const known = new Set((folders ?? []).map((f) => f.id));
  const unfiled = chats?.filter((c) => !c.chat_folder_id || !known.has(c.chat_folder_id)) ?? null;
  const row = (chat: Session) => (
    <ChatRow
      key={chat.id}
      chat={chat}
      activeId={activeId}
      nextId={chats?.find((c) => c.id !== chat.id)?.id ?? null}
      folders={folders ?? []}
      onError={setError}
    />
  );

  /** Files a dragged chat under `folderId`. */
  async function dropInto(folderId: string, chatId: string) {
    if (chats?.find((c) => c.id === chatId)?.chat_folder_id === folderId) return;
    setError(null);
    try {
      await api.updateSession(chatId, { chat_folder_id: folderId });
      notifySessionsChanged(CHAT_LIST);
    } catch (err) {
      setError((err as Error).message);
    }
  }

  return (
    <SidebarGroup>
      <SidebarGroupLabel className="text-sm font-semibold">{t("common.chats")}</SidebarGroupLabel>
      <SidebarGroupAction
        type="button"
        title={t("session.chatsNav.newFolder")}
        aria-label={t("session.chatsNav.newFolder")}
        className="right-9"
        onClick={() => setEditing("new")}
      >
        <FolderPlusIcon />
      </SidebarGroupAction>
      <SidebarGroupAction
        type="button"
        title={t("session.chatsNav.newChat")}
        aria-label={t("session.chatsNav.newChat")}
        disabled={creating}
        className="disabled:opacity-50"
        onClick={() => newChat()}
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
            <p className="px-2 py-1 text-xs text-muted-foreground">{t("common.loading")}</p>
          )}
          {(folders ?? []).map((folder) => (
            <FolderGroup
              key={folder.id}
              folder={folder}
              creating={creating}
              onNewChat={() => newChat(folder.id)}
              onEdit={() => setEditing(folder)}
              onDelete={() => setDeleting(folder)}
              onDropChat={(chatId) => dropInto(folder.id, chatId)}
            >
              {(chats ?? []).filter((c) => c.chat_folder_id === folder.id).map(row)}
            </FolderGroup>
          ))}
          {chats?.length === 0 && (
            <p className="px-2 py-1 text-xs text-muted-foreground">
              {t("session.chatsNav.noChatsYet")}
            </p>
          )}
          {unfiled && unfiled.length > 0 && (
            <SidebarMenuSub className="mx-0 translate-x-0 border-l-0 px-0">
              {unfiled.map(row)}
            </SidebarMenuSub>
          )}
          {archived.length > 0 && (
            <ArchivedChats chats={archived} activeId={activeId} onError={setError} />
          )}
        </SidebarMenu>
      </SidebarGroupContent>
      <ChatFolderDialog
        open={editing !== null}
        folder={editing === "new" ? null : editing}
        onClose={() => setEditing(null)}
      />
      <AlertDialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("session.chatsNav.deleteFolder", { name: deleting?.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("session.chatsNav.itsChatsStayInThe")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                if (deleting) deleteFolder(deleting);
              }}
            >
              {t("session.chatsNav.deleteFolder2")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SidebarGroup>
  );
}

/** What a dragged chat row carries: the chat's id. */
const CHAT_DRAG_TYPE = "application/x-ingenious-chat";

/** One chat's row: its link and its actions. It can be dragged onto a folder. */
function ChatRow({
  chat,
  activeId,
  nextId,
  folders,
  onError,
}: {
  chat: Session;
  activeId: string | null;
  /** Where to go when this chat, being open, leaves the list. */
  nextId: string | null;
  folders: ChatFolder[];
  onError: (message: string | null) => void;
}) {
  return (
    <SidebarMenuSubItem>
      <SidebarMenuSubButton
        asChild
        isActive={chat.id === activeId}
        className="translate-x-0 pl-2 group-focus-within/menu-sub-item:pr-18 group-hover/menu-sub-item:pr-18"
      >
        <Link
          to={`/chats/${chat.id}`}
          aria-current={chat.id === activeId ? "page" : undefined}
          draggable
          onDragStart={(event) => {
            event.dataTransfer.setData(CHAT_DRAG_TYPE, chat.id);
            event.dataTransfer.effectAllowed = "move";
          }}
        >
          {chat.running && (
            <span
              role="status"
              aria-label={t("session.chatsNav.running")}
              className="size-2 shrink-0 animate-pulse rounded-full bg-primary"
            />
          )}
          {chat.pinned && (
            <PinIcon aria-label={t("session.chatsNav.pinned")} className="shrink-0" />
          )}
          <span className="truncate">{chat.title}</span>
        </Link>
      </SidebarMenuSubButton>
      <SessionRowActions
        session={chat}
        project={null}
        active={chat.id === activeId}
        nextSessionId={nextId}
        onError={onError}
        chatFolders={folders}
      />
    </SidebarMenuSubItem>
  );
}

/** A chat folder, open by default, with its chats and its actions. */
function FolderGroup({
  folder,
  creating,
  onNewChat,
  onEdit,
  onDelete,
  onDropChat,
  children,
}: {
  folder: ChatFolder;
  creating: boolean;
  onNewChat: () => void;
  onEdit: () => void;
  onDelete: () => void;
  /** Files the chat dropped on the folder under it. */
  onDropChat: (chatId: string) => void;
  children: ReactNode[];
}) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [over, setOver] = useState(false);
  const carriesChat = (event: DragEvent) => event.dataTransfer.types.includes(CHAT_DRAG_TYPE);
  return (
    <Collapsible defaultOpen>
      <SidebarMenuItem
        data-drop-target={over || undefined}
        className="rounded-md data-[drop-target]:bg-sidebar-accent/60"
        onDragOver={(event) => {
          if (!carriesChat(event)) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(event) => {
          setOver(false);
          const chatId = event.dataTransfer.getData(CHAT_DRAG_TYPE);
          if (!chatId) return;
          event.preventDefault();
          onDropChat(chatId);
        }}
      >
        <CollapsibleTrigger asChild>
          <SidebarMenuButton className="pr-14 data-[state=closed]:[&>svg:last-child]:-rotate-90">
            <FolderIcon />
            <span className="truncate">{folder.name}</span>
            <ChevronDownIcon className="size-3.5! transition-transform" />
          </SidebarMenuButton>
        </CollapsibleTrigger>
        <div className="absolute top-1.5 right-1 flex items-center gap-0.5">
          <DropdownMenu modal={false} onOpenChange={setMenuOpen}>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                title={t("session.chatsNav.folderActions")}
                aria-label={t("session.chatsNav.actionsForFolder", { name: folder.name })}
                className={`${ICON_BUTTON} ${menuOpen ? "" : "md:opacity-0"} group-focus-within/menu-item:opacity-100 group-hover/menu-item:opacity-100`}
              >
                <MoreHorizontalIcon />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent
              side="bottom"
              align="start"
              onCloseAutoFocus={(event) => event.preventDefault()}
            >
              <DropdownMenuItem onSelect={onEdit}>
                <PencilIcon /> {t("session.chatsNav.editFolder")}
              </DropdownMenuItem>
              <DropdownMenuItem variant="destructive" onSelect={onDelete}>
                <Trash2Icon /> {t("session.chatsNav.deleteFolder2")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <button
            type="button"
            title={t("session.chatsNav.newChatInThisFolder")}
            aria-label={t("session.chatsNav.newChatIn", { name: folder.name })}
            disabled={creating}
            className={ICON_BUTTON}
            onClick={onNewChat}
          >
            <MessageSquarePlusIcon />
          </button>
        </div>
        <CollapsibleContent>
          <SidebarMenuSub className="mx-0 translate-x-0 border-l-0 px-0 pl-3">
            {children.length > 0 ? (
              children
            ) : (
              <p className="px-2 py-1 text-xs text-muted-foreground">
                {t("session.chatsNav.noChatsInThisFolder")}
              </p>
            )}
          </SidebarMenuSub>
        </CollapsibleContent>
      </SidebarMenuItem>
    </Collapsible>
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
            <span className="truncate">
              {t("session.chatsNav.archived", { count: chats.length })}
            </span>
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
                  title={t("session.chatsNav.restoreChat")}
                  aria-label={t("session.chatsNav.restore", { title: chat.title })}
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
