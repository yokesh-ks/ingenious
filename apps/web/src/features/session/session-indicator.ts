import type { DotMatrixState } from "@/components/ai-elements/dot-matrix";
import type { SessionItem } from "./session-reducer";

/** The states a session indicator can show. */
export type SessionIndicatorState = Extract<DotMatrixState, "offline" | "thinking" | "waiting">;

/** What a session is doing, as far as its indicator needs to know. */
export interface SessionActivity {
  running: boolean;
  /** An approval card or question waits for the user's answer. */
  awaitingApproval?: boolean;
  /** `false` while the live connection to the host is down. */
  connected?: boolean;
}

/**
 * The DotMatrix state for a session (PRD 2.0 §19.2): waiting while a card
 * needs the user, thinking while the agent works, offline without a
 * connection, and nothing for an idle session.
 */
export function sessionIndicatorState(activity: SessionActivity): SessionIndicatorState | null {
  if (activity.connected === false) return "offline";
  if (!activity.running) return null;
  return activity.awaitingApproval ? "waiting" : "thinking";
}

/** True when an approval card or question in `items` still waits for an answer. */
export function hasPendingCard(items: readonly SessionItem[]): boolean {
  return items.some(
    (item) =>
      item.role === "tool" &&
      (item.approval?.status === "pending" || item.question?.status === "pending"),
  );
}
