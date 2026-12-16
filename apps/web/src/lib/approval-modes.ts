import type { ApprovalMode } from "@/api/types";
import { t } from "@/i18n";

/** The approval modes, least autonomous first (PRD §6.1 Approval modes). */
export const APPROVAL_MODES: { mode: ApprovalMode; label: string; description: string }[] = [
  {
    mode: "ask",
    get label() {
      return t("lib.approvalMode.ask");
    },
    get description() {
      return t("lib.approvalMode.approveEveryEditAndCommandDescription");
    },
  },
  {
    mode: "auto_edit",
    get label() {
      return t("lib.approvalMode.autoEdit");
    },
    get description() {
      return t("lib.approvalMode.editsApplyFreelyCommandsNeedDescription");
    },
  },
  {
    mode: "full_auto",
    get label() {
      return t("lib.approvalMode.fullAuto");
    },
    get description() {
      return t("lib.approvalMode.everythingRunsInsideTheSandboxDescription");
    },
  },
];

export function approvalModeLabel(mode: ApprovalMode): string {
  return APPROVAL_MODES.find((m) => m.mode === mode)?.label ?? mode;
}
