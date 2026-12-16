import type { HelperRun } from "@/features/session/session-reducer";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import { rowDetail, toolDisplayName } from "../../model/build-chat";
import { CARD } from "./card-shell";

/**
 * What a helper agent did (PRD §6.1 Subagents): each of its calls, named
 * with the helper that made it, and the call's result.
 */
export default function HelperCalls({ helper }: { helper: HelperRun }) {
  if (helper.calls.length === 0) return null;
  return (
    <ol
      aria-label={t("chat.helperCalls.calls", { name: helper.name })}
      className={cn(CARD, "flex flex-col gap-2 px-4 py-3")}
    >
      {helper.calls.map((call) => {
        const detail = rowDetail(call.args).text;
        return (
          <li key={call.callId} data-helper-call={call.callId} className="flex flex-col gap-1">
            <span className="text-xs text-muted-foreground">
              <span className="font-medium">{helper.name}</span>
              {` · ${toolDisplayName(call.name)}${detail ? ` · ${detail}` : ""}`}
            </span>
            {call.status === "running" ? (
              <span role="status" className="text-[11px] text-muted-foreground">
                {t("chat.helperCalls.running")}
              </span>
            ) : (
              <pre
                className={cn(
                  "max-h-32 overflow-auto font-mono text-[11px] leading-4 whitespace-pre-wrap",
                  call.status === "error" && "text-destructive",
                )}
              >
                {call.output}
              </pre>
            )}
          </li>
        );
      })}
    </ol>
  );
}
