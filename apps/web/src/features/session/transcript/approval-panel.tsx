import { ShieldAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { type MessageKey, t } from "@/i18n";
import type { ApprovalDecision, PackageWarning, SkillSource } from "@/protocol";
import type { Approval } from "../reducer";

const ASK: Record<Approval["kind"], MessageKey> = {
  edit: "chat.approvalPanel.applyThisEdit",
  command: "chat.approvalPanel.runThisCommand",
  skill: "chat.approvalPanel.saveThisSkill",
  browser_tab: "chat.approvalPanel.openATabInYourBrowser",
  web_fetch: "chat.approvalPanel.fetchThisPage",
};

const DECIDED: Record<ApprovalDecision, MessageKey> = {
  approve: "chat.approvalPanel.approved",
  deny: "chat.approvalPanel.denied",
  always_allow: "chat.approvalPanel.alwaysAllowed",
};

/** A diff's lines with their place, which is their key: lines of one diff never move. */
function numbered(text: string): Array<{ n: number; line: string }> {
  return text.split("\n").map((line, n) => ({ n, line }));
}

function warningText(warning: PackageWarning): string {
  const concern = warning.concern;
  if (concern.kind === "looks_like") {
    return t("chat.approvalPanel.packageLooksLike", {
      package: warning.package,
      popular: concern.popular,
    });
  }
  if (concern.kind === "install_script") {
    return t("chat.approvalPanel.packageInstallScript", { package: warning.package });
  }
  return t("chat.approvalPanel.packageFlagged", { package: warning.package });
}

/**
 * An approval the agent waits on: what it wants to do, and the answers. Once
 * answered it shows the decision; `onAnswer` is absent for a viewer who only watches.
 */
export function ApprovalPanel({
  approval,
  onAnswer,
}: {
  approval: Approval;
  onAnswer?: (decision: ApprovalDecision, folder?: SkillSource) => void;
}) {
  const waiting = approval.decision === null;
  const target = approval.command ?? approval.path;
  return (
    <section
      aria-label={t("chat.approvalPanel.approvalNeeded")}
      className={
        waiting
          ? "flex flex-col gap-2 rounded-lg border border-decide/40 bg-decide-wash p-3"
          : "flex flex-col gap-2 rounded-lg border border-line bg-surface p-3"
      }
    >
      <header className="flex items-center gap-2 text-sm font-medium">
        <ShieldAlert
          aria-hidden
          className={waiting ? "size-4 text-decide" : "size-4 text-ink-muted"}
        />
        <span className="flex-1">{t(ASK[approval.kind])}</span>
        {approval.decision && (
          <Badge variant={approval.decision === "deny" ? "fault" : "done"}>
            {t(DECIDED[approval.decision])}
          </Badge>
        )}
      </header>
      {target && (
        <pre className="overflow-x-auto rounded-md bg-surface-sunken px-2.5 py-1.5 font-mono text-xs">
          {target}
        </pre>
      )}
      {approval.diff && (
        <pre className="max-h-64 overflow-auto rounded-md bg-surface-sunken px-2.5 py-1.5 font-mono text-xs">
          {numbered(approval.diff).map(({ n, line }) => (
            <span
              key={n}
              className={
                line.startsWith("+")
                  ? "block text-added"
                  : line.startsWith("-")
                    ? "block text-removed"
                    : "block"
              }
            >
              {line || " "}
            </span>
          ))}
        </pre>
      )}
      {approval.kind === "browser_tab" && (
        <p className="text-sm text-ink-muted">{t("chat.approvalPanel.theAgentWillActThere")}</p>
      )}
      {approval.packageWarnings.length > 0 && (
        <div role="alert" className="flex flex-col gap-1 text-sm text-fault">
          <p className="font-medium">{t("chat.approvalPanel.checkPackages")}</p>
          <ul className="list-disc pl-5">
            {approval.packageWarnings.map((w) => (
              <li key={w.package}>{warningText(w)}</li>
            ))}
          </ul>
        </div>
      )}
      {waiting && onAnswer && (
        <div className="flex flex-wrap gap-2">
          {approval.kind === "skill" ? (
            <>
              <Button
                size="sm"
                onClick={() => onAnswer("approve", approval.skillFolders[0] ?? "project")}
              >
                {approval.skillUpdate
                  ? t("chat.approvalPanel.updateSkill")
                  : approval.skillFolders[0] === "user"
                    ? t("chat.approvalPanel.saveToMySkills")
                    : t("chat.approvalPanel.saveToThisProject")}
              </Button>
              <Button size="sm" variant="outline" onClick={() => onAnswer("deny")}>
                {approval.skillUpdate
                  ? t("chat.approvalPanel.donTUpdate")
                  : t("chat.approvalPanel.donTSave")}
              </Button>
            </>
          ) : (
            <>
              <Button size="sm" onClick={() => onAnswer("approve")}>
                {t("chat.approvalPanel.approve")}
              </Button>
              <Button size="sm" variant="outline" onClick={() => onAnswer("always_allow")}>
                {t("chat.approvalPanel.alwaysAllow")}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => onAnswer("deny")}>
                {t("chat.approvalPanel.deny")}
              </Button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
