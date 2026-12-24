import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, History, MessageSquare, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Textarea } from "@/components/ui/textarea";
import { hostKeys, useHost, useQueryClient } from "@/host";
import { dateTime, type MessageKey, t } from "@/i18n";
import type { Scratchpad, ScratchpadVersionSource } from "@/protocol";
import { SessionView } from "../session/session-view";
import {
  saveScratchpad,
  useDeleteScratchpad,
  usePromote,
  useRestoreVersion,
  useScratchpad,
  useScratchpadChat,
  useVersions,
} from "./api";

/** How long typing pauses before the scratchpad saves. */
export const SAVE_AFTER_MS = 700;

const SOURCE: Record<ScratchpadVersionSource, MessageKey> = {
  create: "scratchpad.source.create",
  edit: "scratchpad.source.edit",
  chat: "scratchpad.source.chat",
  restore: "scratchpad.source.restore",
};

/** One scratchpad: its title and notes, saved as you type, with versions, promotion and a chat beside it. */
export function ScratchpadPage({ id }: { id: string }) {
  const pad = useScratchpad(id);
  if (pad.isPending) return null;
  if (pad.isError) {
    return (
      <p role="alert" className="p-8 text-sm text-fault">
        {pad.error.message}
      </p>
    );
  }
  return <Editor key={pad.data.id} initial={pad.data} />;
}

function Editor({ initial }: { initial: Scratchpad }) {
  const host = useHost();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const [shown, setShown] = useState(initial);
  const [title, setTitle] = useState(initial.title);
  const [body, setBody] = useState(initial.body);
  const [state, setState] = useState<"saved" | "saving" | "unsaved">("saved");
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chatOpen, setChatOpen] = useState(Boolean(initial.chat_id));
  const latest = useRef(shown);
  const chat = useScratchpadChat(initial.id);
  const promote = usePromote(initial.id);
  const remove = useDeleteScratchpad(initial.id);
  const dirty = title !== shown.title || body !== shown.body;

  useEffect(() => {
    if (!dirty) return;
    const timer = setTimeout(() => {
      setState("saving");
      saveScratchpad(host, initial.id, latest.current, { title, body })
        .then(({ saved, merged }) => {
          latest.current = saved;
          setShown(saved);
          if (merged) {
            setBody(saved.body);
            setNotice(t("scratchpad.changedByChat"));
          }
          queries.setQueryData(hostKeys.detail("scratchpads", initial.id), saved);
          setError(null);
          setState("saved");
        })
        .catch((e: Error) => {
          setError(e.message);
          setState("unsaved");
        });
    }, SAVE_AFTER_MS);
    return () => clearTimeout(timer);
  }, [dirty, title, body, host, initial.id, queries]);

  const promoteBlocked = dirty
    ? t("scratchpad.promoteNeedsSave")
    : !title.trim()
      ? t("scratchpad.promoteNeedsTitle")
      : !body.trim()
        ? t("scratchpad.promoteNeedsText")
        : null;
  const status = dirty && state === "saved" ? "unsaved" : state;

  return (
    <div className="flex h-full min-h-0">
      <div className="flex min-w-0 flex-1 flex-col overflow-y-auto">
        <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 px-6 py-6">
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="ghost" size="sm" className="gap-1.5" asChild>
              <Link to="/chat/scratchpads">
                <ArrowLeft aria-hidden className="size-4" />
                {t("scratchpad.back")}
              </Link>
            </Button>
            <span role="status" className="text-xs text-ink-muted">
              {status === "saving"
                ? t("scratchpad.saving")
                : status === "saved"
                  ? t("scratchpad.saved")
                  : t("scratchpad.unsaved")}
            </span>
            <div className="ml-auto flex flex-wrap items-center gap-1">
              <Versions
                id={initial.id}
                onRestored={(saved) => {
                  latest.current = saved;
                  setShown(saved);
                  setTitle(saved.title);
                  setBody(saved.body);
                }}
              />
              <Button
                variant="ghost"
                size="sm"
                disabled={Boolean(promoteBlocked) || promote.isPending}
                title={promoteBlocked ?? undefined}
                onClick={() => promote.mutate("wiki")}
              >
                {shown.wiki_page_id ? t("scratchpad.updateWiki") : t("scratchpad.promoteToWiki")}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                disabled={Boolean(promoteBlocked) || promote.isPending}
                title={promoteBlocked ?? undefined}
                onClick={() => promote.mutate("artifact")}
              >
                {shown.artifact_id
                  ? t("scratchpad.republishArtifact")
                  : t("scratchpad.publishAsArtifact")}
              </Button>
              <Button
                variant={chatOpen ? "secondary" : "ghost"}
                size="sm"
                className="gap-1.5"
                aria-pressed={chatOpen}
                disabled={chat.isPending}
                onClick={() => {
                  if (chatOpen) return setChatOpen(false);
                  if (shown.chat_id) return setChatOpen(true);
                  chat.mutate(undefined, {
                    onSuccess: (session) => {
                      setShown((s) => ({ ...s, chat_id: session.id }));
                      setChatOpen(true);
                    },
                  });
                }}
              >
                <MessageSquare aria-hidden className="size-4" />
                {chat.isPending ? t("scratchpad.chatOpening") : t("scratchpad.chat")}
              </Button>
              <AlertDialog>
                <AlertDialogTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-8"
                    aria-label={t("scratchpad.deleteQuestion")}
                  >
                    <Trash2 aria-hidden className="size-4" />
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle>{t("scratchpad.deleteQuestion")}</AlertDialogTitle>
                    <AlertDialogDescription>{t("scratchpad.deleteNote")}</AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>{t("session.branches.cancel")}</AlertDialogCancel>
                    <AlertDialogAction
                      onClick={() =>
                        remove.mutate(undefined, {
                          onSuccess: () => void navigate({ to: "/chat/scratchpads" }),
                        })
                      }
                    >
                      {t("web.scratchpad.delete")}
                    </AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            </div>
          </div>
          {promote.isSuccess && (
            <p role="status" className="text-sm text-done">
              {promote.variables === "wiki"
                ? t("scratchpad.promotedToWiki")
                : t("scratchpad.publishedAsArtifact")}
            </p>
          )}
          {(notice || error || promote.error) && (
            <p
              role="alert"
              className={error || promote.error ? "text-sm text-fault" : "text-sm text-ink-muted"}
            >
              {error ?? promote.error?.message ?? notice}
            </p>
          )}
          <Input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder={t("scratchpad.untitled")}
            aria-label={t("scratchpad.title")}
            className="h-auto border-0 px-0 text-[length:var(--text-xl)] font-semibold shadow-none focus-visible:ring-0"
          />
          <Textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder={t("scratchpad.bodyPlaceholder")}
            aria-label={t("scratchpad.body")}
            className="min-h-[60vh] resize-none border-0 px-0 font-mono text-sm leading-relaxed shadow-none focus-visible:ring-0"
          />
        </div>
      </div>
      {chatOpen && shown.chat_id && (
        <aside
          aria-label={t("scratchpad.chat")}
          className="flex w-[min(28rem,45%)] shrink-0 flex-col border-l border-line"
        >
          <SessionView key={shown.chat_id} sessionId={shown.chat_id} />
        </aside>
      )}
    </div>
  );
}

function Versions({ id, onRestored }: { id: string; onRestored: (saved: Scratchpad) => void }) {
  const [open, setOpen] = useState(false);
  const versions = useVersions(id, open);
  const restore = useRestoreVersion(id);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="sm" className="gap-1.5">
          <History aria-hidden className="size-4" />
          {t("scratchpad.versions")}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80">
        <ul
          className="flex max-h-80 flex-col gap-1 overflow-y-auto"
          aria-label={t("scratchpad.versions")}
        >
          {(versions.data ?? []).toReversed().map((version) => (
            <li key={version.seq} className="flex items-center gap-2 text-sm">
              <span className="min-w-0 flex-1">
                <span className="block">{dateTime(version.saved_at)}</span>
                <span className="block text-xs text-ink-muted">{t(SOURCE[version.source])}</span>
              </span>
              <Button
                variant="ghost"
                size="sm"
                aria-label={t("scratchpad.restoreLabel", { time: dateTime(version.saved_at) })}
                disabled={restore.isPending}
                onClick={() =>
                  restore.mutate(version.seq, {
                    onSuccess: (saved) => {
                      onRestored(saved);
                      setOpen(false);
                    },
                  })
                }
              >
                {t("scratchpad.restore")}
              </Button>
            </li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  );
}
