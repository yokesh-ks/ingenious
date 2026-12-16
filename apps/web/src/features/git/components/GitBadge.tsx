import { GitBranchIcon } from "lucide-react";
import type { GitStatus } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { t } from "@/i18n";

/** The project's branch and how many files have changes. */
export default function GitBadge({ status }: { status: GitStatus | null }) {
  if (!status) return null;
  const counts = [
    status.staged > 0 && t("git.gitBadge.staged", { count: status.staged }),
    status.changed > 0 && t("git.gitBadge.changed", { count: status.changed }),
  ].filter(Boolean);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label={t("git.gitBadge.gitStatus")}
      className="flex items-center gap-1.5"
    >
      <Badge variant="outline" className="max-w-48">
        <GitBranchIcon aria-hidden />
        <span className="truncate">
          {status.detached
            ? t("git.gitBadge.detachedAt", { branch: status.branch ?? "?" })
            : (status.branch ?? t("git.gitBadge.unknown"))}
        </span>
      </Badge>
      <span className="text-xs text-muted-foreground">
        {counts.length > 0 ? counts.join(" · ") : t("git.gitBadge.noChanges")}
      </span>
    </div>
  );
}
