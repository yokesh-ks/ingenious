import {
  ArchiveIcon,
  ArrowUpRightIcon,
  CheckIcon,
  CodeIcon,
  CopyIcon,
  DownloadIcon,
  FolderIcon,
  FolderInputIcon,
  FolderMinusIcon,
  FolderOpenIcon,
  FolderXIcon,
  GitForkIcon,
  GitPullRequestCreateIcon,
  MoreHorizontalIcon,
  PinIcon,
  PinOffIcon,
  SquarePenIcon,
  SquareTerminalIcon,
  Trash2Icon,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/api/client";
import type { ChatFolder, OpenApp, Project, Session, UpdateSessionRequest } from "@/api/types";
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
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { notifyPullRequestChanged } from "@/features/git/hooks/use-pull-request";
import MoveToProjectDialog from "@/features/session/components/MoveToProjectDialog";
import RenameDialog from "@/features/session/components/RenameDialog";
import { exportTranscript } from "@/features/session/export-transcript";
import { CHAT_LIST, notifySessionsChanged } from "@/features/session/hooks/use-project-sessions";
import { type MessageKey, t } from "@/i18n";
import { fileManagerName, shortcutLabel } from "@/lib/platform";
import { navigate } from "@/lib/router";
import { cn } from "@/lib/utils";

const ICON_BUTTON =
  "flex size-5 items-center justify-center rounded-md text-sidebar-foreground outline-hidden hover:bg-sidebar-accent focus-visible:ring-2 ring-sidebar-ring [&>svg]:size-3.5";

interface SessionRowActionsProps {
  session: Session;
  /** The session's project; `null` for a chat, which has no folder actions. */
  project: Project | null;
  /** The session open on the page; the keyboard shortcuts act on it. */
  active: boolean;
  /** Where to go when the open session is archived. */
  nextSessionId: string | null;
  /** A failure to show; `null` clears the last one. */
  onError: (message: string | null) => void;
  /** For a chat, the chat folders it can move into (PRD §6.2 Chats). */
  chatFolders?: ChatFolder[];
}

/** The row's labels, worded for a project session or for a chat. */
const WORDS = {
  session: {
    actions: "session.sessionRowActions.sessionActions",
    pin: "session.sessionRowActions.pinSession",
    unpin: "session.sessionRowActions.unpinSession",
    copyId: "session.sessionRowActions.copySessionId",
    archive: "session.sessionRowActions.archiveSession",
    rename: "session.sessionRowActions.renameSession",
    title: "session.sessionRowActions.sessionTitle",
  },
  chat: {
    actions: "session.sessionRowActions.chatActions",
    pin: "session.sessionRowActions.pinChat",
    unpin: "session.sessionRowActions.unpinChat",
    copyId: "session.sessionRowActions.copyChatId",
    archive: "session.sessionRowActions.archiveChat",
    rename: "session.sessionRowActions.renameChat",
    title: "session.sessionRowActions.chatTitle",
  },
} satisfies Record<string, Record<string, MessageKey>>;

/** A session or chat row's icons, shown on hover: its menu, archive and pin. */
export default function SessionRowActions({
  session,
  project,
  active,
  nextSessionId,
  onError,
  chatFolders,
}: SessionRowActionsProps) {
  const [renaming, setRenaming] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [moving, setMoving] = useState(false);
  const [removingWorktree, setRemovingWorktree] = useState(false);
  /** The session's own worktree, while it is still on disk. */
  const worktree = session.worktree && !session.worktree.removed ? session.worktree : null;
  const listId = project ? project.id : CHAT_LIST;
  const base = project ? `/projects/${project.id}` : "/chats";
  const words = project ? WORDS.session : WORDS.chat;

  async function attempt(action: () => Promise<unknown>) {
    onError(null);
    try {
      await action();
    } catch (err) {
      onError((err as Error).message);
    }
  }

  const update = (change: UpdateSessionRequest) =>
    api.updateSession(session.id, change).then(() => notifySessionsChanged(listId));

  const togglePin = () => attempt(() => update({ pinned: !session.pinned }));
  /** Files a chat under a folder, or under none; it keeps what it started with. */
  const moveToFolder = (folderId: string | null) =>
    attempt(() => update({ chat_folder_id: folderId }));
  const copyId = () => attempt(() => navigator.clipboard.writeText(session.id));
  // A chat, or a session in its own worktree, opens its own folder.
  const openIn = (app: OpenApp) =>
    attempt(() =>
      api.openProjectIn(project && !session.worktree ? project.id : { session: session.id }, app),
    );
  const exportJson = () => attempt(() => exportTranscript(session.id));

  // A chat has no project to fork into.
  const fork = () =>
    attempt(async () => {
      if (!project) return;
      const created = await api.forkSession(session.id);
      notifySessionsChanged(project.id);
      navigate(`/projects/${project.id}/sessions/${created.id}`);
    });

  /** Where to go once the open session leaves the list. */
  const leave = () => {
    if (!active) return;
    const next = nextSessionId
      ? project
        ? `${base}/sessions/${nextSessionId}`
        : `/chats/${nextSessionId}`
      : project
        ? base
        : "/";
    navigate(next);
  };

  const openPullRequest = () =>
    attempt(async () => {
      const pr = await api.openPullRequest(session.id);
      notifyPullRequestChanged(session.id);
      window.open(pr.url, "_blank", "noopener,noreferrer");
    });

  const archive = () =>
    attempt(async () => {
      await api.updateSession(session.id, { archived: true });
      notifySessionsChanged(listId, session.id);
      leave();
    });

  async function removeWorktree() {
    setBusy(true);
    setDeleteError(null);
    try {
      await api.removeWorktree(session.id);
      setRemovingWorktree(false);
      notifySessionsChanged(listId);
    } catch (err) {
      setDeleteError((err as Error).message);
    } finally {
      setBusy(false);
    }
  }

  async function deleteChat() {
    setBusy(true);
    setDeleteError(null);
    try {
      await api.deleteSession(session.id);
      setDeleting(false);
      notifySessionsChanged(listId, session.id);
      leave();
    } catch (err) {
      setDeleteError((err as Error).message);
    } finally {
      setBusy(false);
    }
  }

  // The listener stays put while these handlers change with every render.
  // A chat has no fork, so its shortcut is left to the browser.
  const handlers = {
    rename: () => setRenaming(true),
    fork: project ? fork : undefined,
    archive,
  };
  const shortcuts = useRef(handlers);
  shortcuts.current = handlers;
  const onKeyDown = useCallback((event: KeyboardEvent) => {
    if (!(event.metaKey || event.ctrlKey)) return;
    const run = event.altKey
      ? { KeyG: shortcuts.current.rename, KeyA: shortcuts.current.archive }[event.code]
      : event.shiftKey && event.code === "KeyF"
        ? shortcuts.current.fork
        : undefined;
    if (!run) return;
    event.preventDefault();
    run();
  }, []);

  useEffect(() => {
    if (!active) return;
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [active, onKeyDown]);

  return (
    <>
      <div
        className={cn(
          "absolute top-1 right-1 flex items-center gap-0.5",
          "group-focus-within/menu-sub-item:opacity-100 group-hover/menu-sub-item:opacity-100",
          menuOpen ? "opacity-100" : "md:opacity-0",
        )}
      >
        <DropdownMenu modal={false} onOpenChange={setMenuOpen}>
          <DropdownMenuTrigger asChild>
            <button
              type="button"
              title={t(words.actions)}
              aria-label={t("session.sessionRowActions.actionsFor", { title: session.title })}
              className={ICON_BUTTON}
            >
              <MoreHorizontalIcon />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            side="bottom"
            align="start"
            className="w-60"
            // Focus belongs in the dialog an item opens, not back on the trigger.
            onCloseAutoFocus={(event) => event.preventDefault()}
          >
            <DropdownMenuItem onSelect={togglePin}>
              {session.pinned ? <PinOffIcon /> : <PinIcon />}
              {t(session.pinned ? words.unpin : words.pin)}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => setRenaming(true)}>
              <SquarePenIcon /> {t("common.rename")}
              <DropdownMenuShortcut>{shortcutLabel("alt", "G")}</DropdownMenuShortcut>
            </DropdownMenuItem>
            {project && (
              <>
                <DropdownMenuItem onSelect={fork}>
                  <GitForkIcon /> {t("session.sessionRowActions.forkSession")}
                  <DropdownMenuShortcut>{shortcutLabel("shift", "F")}</DropdownMenuShortcut>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={openPullRequest}>
                  <GitPullRequestCreateIcon /> {t("session.sessionRowActions.openPullRequest")}
                </DropdownMenuItem>
              </>
            )}
            {!project && chatFolders && (
              <DropdownMenuSub>
                <DropdownMenuSubTrigger>
                  <FolderIcon /> {t("session.sessionRowActions.moveToFolder")}
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent>
                  {chatFolders.map((folder) => (
                    <DropdownMenuItem
                      key={folder.id}
                      disabled={session.chat_folder_id === folder.id}
                      onSelect={() => moveToFolder(folder.id)}
                    >
                      {session.chat_folder_id === folder.id ? <CheckIcon /> : <FolderIcon />}
                      <span className="truncate">{folder.name}</span>
                    </DropdownMenuItem>
                  ))}
                  {chatFolders.length > 0 && <DropdownMenuSeparator />}
                  <DropdownMenuItem
                    disabled={!session.chat_folder_id}
                    onSelect={() => moveToFolder(null)}
                  >
                    <FolderMinusIcon /> {t("session.sessionRowActions.noFolder")}
                  </DropdownMenuItem>
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            )}
            {!project && (
              <DropdownMenuItem onSelect={() => setMoving(true)}>
                <FolderInputIcon /> {t("session.sessionRowActions.moveToProject")}
              </DropdownMenuItem>
            )}
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={copyId}>
              <CopyIcon /> {t(words.copyId)}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={exportJson}>
              <DownloadIcon /> {t("session.sessionRowActions.exportTranscriptAsJson")}
            </DropdownMenuItem>
            {project && (
              <DropdownMenuSub>
                <DropdownMenuSubTrigger>
                  <ArrowUpRightIcon /> {t("session.sessionRowActions.openIn")}
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent>
                  <DropdownMenuItem onSelect={() => openIn("file_manager")}>
                    <FolderOpenIcon /> <span className="capitalize">{fileManagerName()}</span>
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => openIn("vs_code")}>
                    <CodeIcon /> {t("session.sessionRowActions.vsCode")}
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => openIn("terminal")}>
                    <SquareTerminalIcon /> {t("session.sessionRowActions.terminal")}
                  </DropdownMenuItem>
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            )}
            <DropdownMenuSeparator />
            {worktree && (
              <DropdownMenuItem
                disabled={session.running}
                onSelect={() => {
                  setDeleteError(null);
                  setRemovingWorktree(true);
                }}
              >
                <FolderXIcon /> {t("session.sessionRowActions.removeWorktree")}
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onSelect={archive}>
              <ArchiveIcon /> {t(words.archive)}
              <DropdownMenuShortcut>{shortcutLabel("alt", "A")}</DropdownMenuShortcut>
            </DropdownMenuItem>
            {!project && (
              <DropdownMenuItem
                variant="destructive"
                onSelect={() => {
                  setDeleteError(null);
                  setDeleting(true);
                }}
              >
                <Trash2Icon /> {t("session.sessionRowActions.deleteChat")}
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
        <button
          type="button"
          title={t(words.archive)}
          aria-label={t("session.sessionRowActions.archive2", { title: session.title })}
          className={ICON_BUTTON}
          onClick={archive}
        >
          <ArchiveIcon />
        </button>
        <button
          type="button"
          title={t(session.pinned ? words.unpin : words.pin)}
          aria-label={t(
            session.pinned
              ? "session.sessionRowActions.unpinTitle"
              : "session.sessionRowActions.pinTitle",
            { title: session.title },
          )}
          aria-pressed={session.pinned}
          className={ICON_BUTTON}
          onClick={togglePin}
        >
          {session.pinned ? <PinOffIcon /> : <PinIcon />}
        </button>
      </div>
      <RenameDialog
        open={renaming}
        title={t(words.rename)}
        label={t(words.title)}
        initial={session.title}
        onRename={async (title) => {
          await update({ title });
        }}
        onClose={() => setRenaming(false)}
      />
      {!project && (
        <MoveToProjectDialog
          open={moving}
          chat={session}
          onMoved={(moved) => {
            setMoving(false);
            notifySessionsChanged(CHAT_LIST, session.id);
            if (moved.project_id) {
              notifySessionsChanged(moved.project_id);
              navigate(`/projects/${moved.project_id}/sessions/${moved.id}`);
            }
          }}
          onClose={() => setMoving(false)}
        />
      )}
      {worktree && (
        <AlertDialog
          open={removingWorktree}
          onOpenChange={(open) => !open && setRemovingWorktree(false)}
        >
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>
                {t("session.sessionRowActions.removeThisSessionSWorktree")}
              </AlertDialogTitle>
              <AlertDialogDescription>
                {t("session.sessionRowActions.thisDeletesTheFolderBranch", {
                  path: worktree.path,
                  branch: worktree.branch,
                })}
              </AlertDialogDescription>
            </AlertDialogHeader>
            {deleteError && (
              <p role="alert" className="text-sm text-destructive">
                {deleteError}
              </p>
            )}
            <AlertDialogFooter>
              <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                disabled={busy}
                onClick={(event) => {
                  // Stay open until the server answers, to show a refusal here.
                  event.preventDefault();
                  removeWorktree();
                }}
              >
                {t("session.sessionRowActions.removeWorktree")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
      {!project && (
        <AlertDialog open={deleting} onOpenChange={(open) => !open && setDeleting(false)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>
                {t("session.sessionRowActions.deleteChat2", { title: session.title })}
              </AlertDialogTitle>
              <AlertDialogDescription>
                {t("session.sessionRowActions.thisRemovesTheChatAnd")}
              </AlertDialogDescription>
            </AlertDialogHeader>
            {deleteError && (
              <p role="alert" className="text-sm text-destructive">
                {deleteError}
              </p>
            )}
            <AlertDialogFooter>
              <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                disabled={busy}
                onClick={(event) => {
                  // Stay open until the server answers, to show a refusal here.
                  event.preventDefault();
                  deleteChat();
                }}
              >
                {t("session.sessionRowActions.deleteChat")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </>
  );
}
