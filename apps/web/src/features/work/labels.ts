import { t } from "@/i18n";
import type { WorkItemPriority, WorkItemState, WorkRelationKind, WorkStateGroup } from "@/protocol";

export function stateLabel(state: WorkItemState): string {
  switch (state) {
    case "backlog":
      return t("work.state.backlog");
    case "todo":
      return t("work.state.todo");
    case "in_progress":
      return t("work.state.inProgress");
    case "done":
      return t("work.state.done");
    case "cancelled":
      return t("work.state.cancelled");
  }
}

export function priorityLabel(priority: WorkItemPriority): string {
  switch (priority) {
    case "urgent":
      return t("work.priority.urgent");
    case "high":
      return t("work.priority.high");
    case "medium":
      return t("work.priority.medium");
    case "low":
      return t("work.priority.low");
    case "none":
      return t("work.priority.none");
  }
}

export function groupLabel(group: WorkStateGroup): string {
  switch (group) {
    case "backlog":
      return t("work.group.backlog");
    case "unstarted":
      return t("work.group.unstarted");
    case "started":
      return t("work.group.started");
    case "completed":
      return t("work.group.completed");
    case "cancelled":
      return t("work.group.cancelled");
  }
}

export function relationLabel(kind: WorkRelationKind): string {
  switch (kind) {
    case "blocks":
      return t("work.relation.blocks");
    case "blocked_by":
      return t("work.relation.blockedBy");
    case "relates_to":
      return t("work.relation.relatesTo");
    case "duplicates":
      return t("work.relation.duplicates");
    case "duplicated_by":
      return t("work.relation.duplicatedBy");
  }
}

export const stateTone: Record<WorkItemState, string> = {
  backlog: "bg-surface-sunken text-ink-muted",
  todo: "bg-surface-raised text-ink",
  in_progress: "bg-cobalt-wash text-cobalt",
  done: "bg-done-wash text-done",
  cancelled: "bg-surface-sunken text-ink-faint line-through",
};

export const priorityTone: Record<WorkItemPriority, string> = {
  urgent: "text-fault",
  high: "text-decide",
  medium: "text-ink",
  low: "text-ink-muted",
  none: "text-ink-faint",
};

/** "#12" from an item number, which the host sends as a 64-bit integer. */
export const numberLabel = (n: number | bigint) => t("work.item.number", { number: String(n) });

/** An item number typed as "12" or "#12", or null. */
export function parseNumber(text: string): number | null {
  const match = /^#?(\d+)$/.exec(text.trim());
  return match ? Number(match[1]) : null;
}
