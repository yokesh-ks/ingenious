import { FileIcon, MessageSquareIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { FoundSession } from "@/api/types";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { t } from "@/i18n";
import { matchFiles, splitPath } from "@/lib/file-mentions";

/** Most files and sessions the search lists at once, so a project with many
 * of either stays quick to search and to render. */
export const MAX_SEARCH_RESULTS = 20;

/** How long typing must pause before the sessions are searched again. */
const SESSION_SEARCH_DELAY_MS = 150;

/** The address that opens a found session. */
export function sessionPath(session: FoundSession): string {
  return session.project_id
    ? `/projects/${session.project_id}/sessions/${session.id}`
    : `/chats/${session.id}`;
}

/**
 * One search over the project's files and the user's sessions, opened
 * from the composer (PRD §6.2 Projects and session list). Files are
 * matched in the browser from the list the composer loaded; sessions are
 * searched on the server. Both lists are capped.
 */
export default function ComposerSearch({
  open,
  onOpenChange,
  files,
  onChooseFile,
  onChooseSession,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The project's files; `null` while they load or with no project. */
  files: string[] | null;
  onChooseFile: (path: string) => void;
  onChooseSession: (session: FoundSession) => void;
}) {
  const [query, setQuery] = useState("");
  const [sessions, setSessions] = useState<FoundSession[]>([]);
  const trimmed = query.trim();

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      api
        .searchSessions(trimmed, MAX_SEARCH_RESULTS)
        .then((found) => !cancelled && setSessions(found))
        .catch(() => !cancelled && setSessions([]));
    }, SESSION_SEARCH_DELAY_MS);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [open, trimmed]);

  const foundFiles = files
    ? trimmed
      ? matchFiles(files, trimmed, MAX_SEARCH_RESULTS)
      : files.slice(0, MAX_SEARCH_RESULTS)
    : [];

  function close(next: boolean) {
    if (!next) setQuery("");
    onOpenChange(next);
  }

  return (
    <CommandDialog
      open={open}
      onOpenChange={close}
      title={t("session.composerSearch.searchFilesAndSessions")}
      description={t("session.composerSearch.findAFileToMention")}
    >
      <Command shouldFilter={false} label={t("session.composerSearch.searchFilesAndSessions")}>
        <CommandInput
          value={query}
          onValueChange={setQuery}
          placeholder={t("session.composerSearch.searchFilesAndSessions2")}
        />
        <CommandList>
          <CommandEmpty>{t("session.composerSearch.noFilesOrSessionsMatch")}</CommandEmpty>
          {foundFiles.length > 0 && (
            <CommandGroup heading={t("session.composerSearch.files")}>
              {foundFiles.map((path) => {
                const { name, folder } = splitPath(path);
                return (
                  <CommandItem
                    key={`file:${path}`}
                    value={`file:${path}`}
                    onSelect={() => {
                      close(false);
                      onChooseFile(path);
                    }}
                  >
                    <FileIcon aria-hidden />
                    <span className="font-mono">{name}</span>
                    {folder && (
                      <span className="min-w-0 truncate text-muted-foreground">{folder}</span>
                    )}
                  </CommandItem>
                );
              })}
            </CommandGroup>
          )}
          {sessions.length > 0 && (
            <CommandGroup heading={t("session.composerSearch.sessions")}>
              {sessions.map((session) => (
                <CommandItem
                  key={`session:${session.id}`}
                  value={`session:${session.id}`}
                  onSelect={() => {
                    close(false);
                    onChooseSession(session);
                  }}
                >
                  <MessageSquareIcon aria-hidden />
                  <span className="min-w-0 truncate">{session.title}</span>
                  <span className="ml-auto shrink-0 text-xs text-muted-foreground">
                    {session.project_name ?? t("session.composerSearch.chat")}
                  </span>
                </CommandItem>
              ))}
            </CommandGroup>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
