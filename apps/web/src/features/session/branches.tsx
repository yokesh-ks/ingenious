import { Link } from "@tanstack/react-router";
import { ChevronLeft, ChevronRight, GitBranch, Pencil, RefreshCw } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { number, t } from "@/i18n";
import type { SessionBranch } from "@/protocol";
import { useBranch, useBranches, useFork } from "./actions-api";
import { useTranscript } from "./transcript/context";

/**
 * Under a message the user typed: edit it or ask for another reply, each in
 * a new branch, and in a project session start a new session from it.
 */
export function MessageActions({ itemId, text }: { itemId: string; text: string }) {
  const info = useTranscript();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(text);
  const branch = useBranch(info?.sessionId ?? "");
  const fork = useFork(info?.sessionId ?? "");
  const seq = info?.userSeqs[itemId];
  if (!info || info.readOnly || seq === undefined) return null;
  const opened = { onSuccess: info.open };
  const error = branch.error ?? fork.error;
  if (editing) {
    return (
      <form
        className="flex w-full flex-col gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (draft.trim()) branch.mutate({ seq, text: draft.trim() }, opened);
        }}
      >
        <Textarea
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          aria-label={t("session.branches.editLabel")}
          rows={3}
          className="bg-surface"
        />
        <p className="text-xs text-ink-muted">{t("session.branches.editHint")}</p>
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={() => setEditing(false)}>
            {t("session.branches.cancel")}
          </Button>
          <Button type="submit" size="sm" disabled={!draft.trim() || branch.isPending}>
            {t("session.branches.saveAndBranch")}
          </Button>
        </div>
      </form>
    );
  }
  return (
    <div className="flex items-center justify-end gap-0.5 opacity-0 transition-opacity group-hover/message:opacity-100 focus-within:opacity-100">
      <Button
        variant="ghost"
        size="icon"
        className="size-7"
        aria-label={t("session.branches.edit")}
        onClick={() => setEditing(true)}
      >
        <Pencil aria-hidden className="size-3.5" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="size-7"
        aria-label={t("session.branches.regenerate")}
        title={t("session.branches.regenerateHint")}
        disabled={branch.isPending}
        onClick={() => branch.mutate({ seq }, opened)}
      >
        <RefreshCw aria-hidden className="size-3.5" />
      </Button>
      {info.project && (
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-label={t("session.runPanel.branch")}
          title={t("session.runPanel.branchHint")}
          disabled={fork.isPending}
          onClick={() => fork.mutate(seq, opened)}
        >
          <GitBranch aria-hidden className="size-3.5" />
        </Button>
      )}
      {error && (
        <p role="alert" className="text-xs text-fault">
          {t("session.branches.couldNotBranch", { error: error.message })}
        </p>
      )}
    </div>
  );
}

/** Where this session sits among its conversation's branches, with links to the ones before and after. */
export function BranchSwitcher({ sessionId }: { sessionId: string }) {
  const branches = useBranches(sessionId);
  const list = branches.data ?? [];
  const at = list.findIndex((b) => b.session_id === sessionId);
  if (list.length < 2 || at === -1) return null;
  return (
    <nav
      aria-label={t("session.branches.switcher")}
      className="flex items-center gap-0.5 text-xs text-ink-muted"
    >
      <BranchLink branch={list[at - 1]} label={t("session.branches.previous")} icon={ChevronLeft} />
      <span>
        {t("session.branches.position", { at: number(at + 1), count: number(list.length) })}
      </span>
      <BranchLink branch={list[at + 1]} label={t("session.branches.next")} icon={ChevronRight} />
    </nav>
  );
}

function BranchLink({
  branch,
  label,
  icon: Icon,
}: {
  branch?: SessionBranch;
  label: string;
  icon: typeof ChevronLeft;
}) {
  if (!branch) {
    return (
      <Button variant="ghost" size="icon" className="size-6" aria-label={label} disabled>
        <Icon aria-hidden className="size-3.5" />
      </Button>
    );
  }
  return (
    <Button variant="ghost" size="icon" className="size-6" asChild>
      {branch.project_id ? (
        <Link
          to="/repositories/$id/sessions/$sessionId"
          params={{ id: branch.project_id, sessionId: branch.session_id }}
          aria-label={label}
        >
          <Icon aria-hidden className="size-3.5" />
        </Link>
      ) : (
        <Link to="/chats/$sessionId" params={{ sessionId: branch.session_id }} aria-label={label}>
          <Icon aria-hidden className="size-3.5" />
        </Link>
      )}
    </Button>
  );
}
