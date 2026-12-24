import { t } from "@/i18n";
import type {
  ReviewGate,
  ReviewJobState,
  ReviewMemoryKind,
  ReviewMemorySource,
  ReviewSeverity,
  ReviewStyle,
  ReviewTrigger,
  ReviewVerdict,
} from "@/protocol";

export function stateLabel(state: ReviewJobState): string {
  switch (state) {
    case "queued":
      return t("reviewer.jobs.state.queued");
    case "running":
      return t("reviewer.jobs.state.running");
    case "done":
      return t("reviewer.jobs.state.done");
    case "failed":
      return t("reviewer.jobs.state.failed");
  }
}

export function triggerLabel(trigger: ReviewTrigger): string {
  switch (trigger) {
    case "opened":
      return t("reviewer.jobs.trigger.opened");
    case "pushed":
      return t("reviewer.jobs.trigger.pushed");
    case "retry":
      return t("reviewer.jobs.trigger.retry");
    case "rerun":
      return t("reviewer.jobs.trigger.rerun");
  }
}

export function verdictLabel(verdict: ReviewVerdict): string {
  return verdict === "changes_requested"
    ? t("reviewer.jobs.verdict.changes")
    : t("reviewer.jobs.verdict.commented");
}

export function severityLabel(severity: ReviewSeverity): string {
  switch (severity) {
    case "critical":
      return t("reviewer.detail.severity.critical");
    case "high":
      return t("reviewer.detail.severity.high");
    case "medium":
      return t("reviewer.detail.severity.medium");
    case "low":
      return t("reviewer.detail.severity.low");
  }
}

export const severityTone: Record<ReviewSeverity, string> = {
  critical: "bg-fault-wash text-fault",
  high: "bg-decide-wash text-decide",
  medium: "bg-cobalt-wash text-cobalt",
  low: "bg-surface-sunken text-ink-muted",
};

export const GATES: ReviewGate[] = ["off", "critical", "high", "medium", "low"];
export function gateLabel(gate: ReviewGate): string {
  switch (gate) {
    case "off":
      return t("reviewer.gate.off");
    case "critical":
      return t("reviewer.gate.critical");
    case "high":
      return t("reviewer.gate.high");
    case "medium":
      return t("reviewer.gate.medium");
    case "low":
      return t("reviewer.gate.low");
  }
}

export const STYLES: ReviewStyle[] = ["strict", "balanced", "lenient", "roast"];
export function styleLabel(style: ReviewStyle): string {
  switch (style) {
    case "strict":
      return t("reviewer.style.strict");
    case "balanced":
      return t("reviewer.style.balanced");
    case "lenient":
      return t("reviewer.style.lenient");
    case "roast":
      return t("reviewer.style.roast");
  }
}

export const MEMORY_KINDS: ReviewMemoryKind[] = ["convention", "architecture", "feedback"];
export function memoryKindLabel(kind: ReviewMemoryKind): string {
  switch (kind) {
    case "convention":
      return t("reviewer.memory.kind.convention");
    case "architecture":
      return t("reviewer.memory.kind.architecture");
    case "feedback":
      return t("reviewer.memory.kind.feedback");
  }
}

export const MEMORY_SOURCES: ReviewMemorySource[] = ["human", "thread", "review_md"];
export function memorySourceLabel(source: ReviewMemorySource): string {
  switch (source) {
    case "human":
      return t("reviewer.memory.source.human");
    case "thread":
      return t("reviewer.memory.source.thread");
    case "review_md":
      return t("reviewer.memory.source.reviewMd");
  }
}
