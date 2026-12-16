import type { ApprovalDecision, ApprovalKind, SkillSource } from "@/api/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import DiffView from "@/features/git/components/DiffView";
import type { Approval } from "@/features/session/session-reducer";
import { type MessageKey, t } from "@/i18n";
import { cn } from "@/lib/utils";

const ANSWERS: Record<ApprovalDecision, MessageKey> = {
  approve: "chat.approvalPanel.approved",
  deny: "chat.approvalPanel.denied",
  always_allow: "chat.approvalPanel.alwaysAllowed",
};

/** Where a drafted skill can be saved, as its save button says it. */
const SAVE_TO: Partial<Record<SkillSource, MessageKey>> = {
  user: "chat.approvalPanel.saveToMySkills",
  project: "chat.approvalPanel.saveToThisProject",
};

const TITLES: Record<ApprovalKind, MessageKey> = {
  command: "chat.approvalPanel.runThisCommand",
  edit: "chat.approvalPanel.applyThisEdit",
  skill: "chat.approvalPanel.saveThisSkill",
  browser_tab: "chat.approvalPanel.openATabInYourBrowser",
};

/**
 * The approval card: the exact command or diff, and the answer buttons. A
 * drafted skill shows its files as a diff and one save button for each
 * folder it may go to; it has no "Always allow". A proposed change to an
 * existing skill shows "Update skill <name>" and a single update button.
 * A tab in the user's own browser is asked about each time, so it has no
 * "Always allow" either.
 */
export default function ApprovalPanel({
  approval,
  onAnswer,
}: {
  approval: Approval;
  onAnswer?: (decision: ApprovalDecision, folder?: SkillSource) => void;
}) {
  if (approval.status !== "pending") {
    return (
      <p
        className={cn(
          "mb-1.5 text-xs font-medium",
          approval.status === "deny" ? "text-destructive" : "text-muted-foreground",
        )}
      >
        {t(ANSWERS[approval.status])}
      </p>
    );
  }
  return (
    <Card
      className="mb-1.5 border border-[#e5ad1c] p-0 rounded-sm gap-4"
      role="region"
      aria-label={t("chat.approvalPanel.approvalNeeded")}
    >
      <CardHeader className="bg-[#e5ad1c] py-2 rounded-none">
        <CardTitle className="text-xs font-medium">
          {approval.skillUpdate
            ? t("chat.approvalPanel.updateSkillName", { name: approval.path })
            : t(TITLES[approval.kind])}
        </CardTitle>
      </CardHeader>
      <CardContent>
        {approval.kind === "browser_tab" && approval.command !== null && (
          <div className="space-y-1 text-xs">
            <p className="font-medium">{approval.command}.</p>
            <p className="text-muted-foreground">{t("chat.approvalPanel.theAgentWillActThere")}</p>
          </div>
        )}
        {approval.kind !== "browser_tab" && approval.command !== null && (
          <pre className="overflow-x-auto rounded bg-muted px-2 py-1 font-mono text-xs">
            {approval.command}
          </pre>
        )}
        {approval.path !== null && (
          <code className="block font-mono text-xs text-muted-foreground">{approval.path}</code>
        )}
        {approval.diff !== null && <DiffView diff={approval.diff} />}
      </CardContent>
      {onAnswer && (
        <CardFooter className="mb-4">
          <div className="flex flex-wrap gap-2">
            {approval.kind === "skill" ? (
              (approval.skillFolders ?? []).map((folder, i) => (
                <Button
                  key={folder}
                  size="sm"
                  variant={i === 0 ? "default" : "secondary"}
                  onClick={() => onAnswer("approve", folder)}
                >
                  {approval.skillUpdate
                    ? t("chat.approvalPanel.updateSkill")
                    : SAVE_TO[folder]
                      ? t(SAVE_TO[folder])
                      : t("common.save")}
                </Button>
              ))
            ) : (
              <Button size="sm" onClick={() => onAnswer("approve")}>
                {t("chat.approvalPanel.approve")}
              </Button>
            )}
            <Button size="sm" variant="outline" onClick={() => onAnswer("deny")}>
              {approval.skillUpdate
                ? t("chat.approvalPanel.donTUpdate")
                : approval.kind === "skill"
                  ? t("chat.approvalPanel.donTSave")
                  : t("chat.approvalPanel.deny")}
            </Button>
            {approval.kind !== "skill" && approval.kind !== "browser_tab" && (
              <Button size="sm" variant="ghost" onClick={() => onAnswer("always_allow")}>
                {t("chat.approvalPanel.alwaysAllow")}
              </Button>
            )}
          </div>
        </CardFooter>
      )}
    </Card>
  );
}
