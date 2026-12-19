import { DotMatrix } from "@/components/ai-elements/dot-matrix";
import { t } from "@/i18n";
import { type SessionActivity, sessionIndicatorState } from "../session-indicator";

const LABELS = {
  offline: () => t("session.sessionIndicator.offline"),
  thinking: () => t("session.sessionIndicator.thinking"),
  waiting: () => t("session.sessionIndicator.waiting"),
} as const;

/** A session's DotMatrix, or nothing while the session is idle. */
export function SessionIndicator({
  className,
  ...activity
}: SessionActivity & { className?: string }) {
  const state = sessionIndicatorState(activity);
  if (!state) return null;
  return <DotMatrix state={state} label={LABELS[state]()} className={className ?? "size-3"} />;
}
