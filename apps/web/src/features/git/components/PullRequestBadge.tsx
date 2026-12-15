import {
  GitMergeIcon,
  GitPullRequestClosedIcon,
  GitPullRequestDraftIcon,
  GitPullRequestIcon,
} from "lucide-react";
import type { PullRequestState, SessionPullRequest } from "@/api/types";
import { Badge } from "@/components/ui/badge";

const STATES: Record<PullRequestState, { label: string; Icon: typeof GitPullRequestIcon }> = {
  open: { label: "Open", Icon: GitPullRequestIcon },
  draft: { label: "Draft", Icon: GitPullRequestDraftIcon },
  merged: { label: "Merged", Icon: GitMergeIcon },
  closed: { label: "Closed", Icon: GitPullRequestClosedIcon },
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
  const { label, Icon } = STATES[pullRequest.state];
  return (
    <a
      href={pullRequest.url}
      target="_blank"
      rel="noopener noreferrer"
      aria-label={`Pull request #${pullRequest.number}: ${label}`}
      title={error ? `${pullRequest.title}. Could not refresh: ${error}` : pullRequest.title}
      className="shrink-0 rounded-md outline-hidden focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Badge variant={pullRequest.state === "closed" ? "secondary" : "outline"}>
        <Icon aria-hidden />#{pullRequest.number} {label}
      </Badge>
    </a>
  );
}
