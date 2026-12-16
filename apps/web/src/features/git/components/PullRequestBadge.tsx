import {
  GitMergeIcon,
  GitPullRequestClosedIcon,
  GitPullRequestDraftIcon,
  GitPullRequestIcon,
} from "lucide-react";
import type { PullRequestState, SessionPullRequest } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { type MessageKey, t } from "@/i18n";

const STATES: Record<PullRequestState, { label: MessageKey; Icon: typeof GitPullRequestIcon }> = {
  open: { label: "git.pullRequestBadge.open", Icon: GitPullRequestIcon },
  draft: { label: "git.pullRequestBadge.draft", Icon: GitPullRequestDraftIcon },
  merged: { label: "git.pullRequestBadge.merged", Icon: GitMergeIcon },
  closed: { label: "git.pullRequestBadge.closed", Icon: GitPullRequestClosedIcon },
};

/**
 * The session's pull request: its number and where it stands, linking to
 * it on GitHub. `error` says why the state shown may be out of date.
 */
export default function PullRequestBadge({
  pullRequest,
  error = null,
}: {
  pullRequest: SessionPullRequest | null;
  error?: string | null;
}) {
  if (!pullRequest) return null;
  const { label: labelKey, Icon } = STATES[pullRequest.state];
  const label = t(labelKey);
  return (
    <a
      href={pullRequest.url}
      target="_blank"
      rel="noopener noreferrer"
      aria-label={t("git.pullRequestBadge.pullRequest", { number: pullRequest.number, label })}
      title={
        error
          ? t("git.pullRequestBadge.couldNotRefresh", { title: pullRequest.title, error })
          : pullRequest.title
      }
      className="shrink-0 rounded-md outline-hidden focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Badge variant={pullRequest.state === "closed" ? "secondary" : "outline"}>
        <Icon aria-hidden />#{pullRequest.number} {label}
      </Badge>
    </a>
  );
}
