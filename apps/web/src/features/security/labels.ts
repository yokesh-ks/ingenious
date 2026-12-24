import { t } from "@/i18n";

const SEVERITY: Record<string, () => string> = {
  critical: () => t("security.severity.critical"),
  high: () => t("security.severity.high"),
  medium: () => t("security.severity.medium"),
  low: () => t("security.severity.low"),
  info: () => t("security.severity.info"),
};
export const severityLabel = (s: string) => SEVERITY[s]?.() ?? s;

/** The dot colour for a severity, worst in the strongest tone. */
export function severityDot(s: string): string {
  switch (s) {
    case "critical":
      return "bg-fault";
    case "high":
      return "bg-decide";
    case "medium":
      return "bg-decide/60";
    case "low":
      return "bg-cobalt";
    default:
      return "bg-ink-faint";
  }
}

export const STATUSES = ["open", "dismissed", "false_positive", "fixed", "all"] as const;
const STATUS: Record<string, () => string> = {
  open: () => t("security.status.open"),
  dismissed: () => t("security.status.dismissed"),
  false_positive: () => t("security.status.falsePositive"),
  fixed: () => t("security.status.fixed"),
  all: () => t("security.status.all"),
};
export const statusLabel = (s: string) => STATUS[s]?.() ?? s;

export const SCAN_KINDS = ["dependencies", "secrets", "code"] as const;
const SCAN_KIND: Record<string, () => string> = {
  dependencies: () => t("security.scan.kind.dependencies"),
  secrets: () => t("security.scan.kind.secrets"),
  code: () => t("security.scan.kind.code"),
};
export const scanKindLabel = (k: string) => SCAN_KIND[k]?.() ?? k;

const SCAN_STATE: Record<string, () => string> = {
  queued: () => t("security.scan.state.queued"),
  running: () => t("security.scan.state.running"),
  done: () => t("security.scan.state.done"),
  failed: () => t("security.scan.state.failed"),
};
export const scanStateLabel = (s: string) => SCAN_STATE[s]?.() ?? s;

const SIM_STATE: Record<string, () => string> = {
  pending: () => t("security.simulation.state.pending"),
  running: () => t("security.simulation.state.running"),
  done: () => t("security.simulation.state.done"),
  failed: () => t("security.simulation.state.failed"),
  rejected: () => t("security.simulation.state.rejected"),
};
export const simulationStateLabel = (s: string) => SIM_STATE[s]?.() ?? s;

const CONNECTION_STATUS: Record<string, () => string> = {
  new: () => t("security.connection.status.new"),
  syncing: () => t("security.connection.status.syncing"),
  ok: () => t("security.connection.status.ok"),
  error: () => t("security.connection.status.error"),
};
export const connectionStatusLabel = (s: string) => CONNECTION_STATUS[s]?.() ?? s;

const PLAN: Record<string, () => string> = {
  starter: () => t("security.plan.starter"),
  pro: () => t("security.plan.pro"),
  team: () => t("security.plan.team"),
  enterprise: () => t("security.plan.enterprise"),
};
export const planLabel = (p: string) => PLAN[p]?.() ?? t("security.plan.free");

/** A state badge's colours: running and waiting in blue or amber, done green, failed red. */
export function stateTone(state: string): string {
  switch (state) {
    case "running":
    case "syncing":
    case "queued":
      return "bg-cobalt-wash text-cobalt";
    case "pending":
      return "bg-decide-wash text-decide";
    case "done":
    case "ok":
      return "bg-done-wash text-done";
    case "failed":
    case "error":
      return "bg-fault-wash text-fault";
    default:
      return "bg-surface-sunken text-ink-muted";
  }
}
