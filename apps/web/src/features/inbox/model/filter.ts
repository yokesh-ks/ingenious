import type { InboxEvent, InboxKind } from "@/api/types";

/** The inbox's kind filters, each a group of event kinds. */
export const inboxFilters = ["all", "attention", "runs", "reviews", "other"] as const;
export type InboxFilter = (typeof inboxFilters)[number];

const GROUP: Record<InboxKind, Exclude<InboxFilter, "all">> = {
  approval_requested: "attention",
  agent_question: "attention",
  run_finished: "runs",
  run_failed: "runs",
  review_completed: "reviews",
  scan_completed: "reviews",
  routine_delivered: "other",
  usage_alert: "other",
  capture: "other",
};

/** The events that pass the kind filter and, when asked, are unread. */
export function filterInbox(
  events: InboxEvent[],
  filter: InboxFilter,
  unreadOnly: boolean,
): InboxEvent[] {
  return events.filter(
    (e) => (filter === "all" || GROUP[e.kind] === filter) && (!unreadOnly || !e.read),
  );
}

/** Whether the inbox can answer the event's approval card itself. */
export function canAnswer(event: InboxEvent): boolean {
  return (
    event.kind === "approval_requested" && !event.read && !!event.session_id && !!event.call_id
  );
}
