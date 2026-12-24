import { Flame } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { number, percent, relative, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { UsageBoardRow, UsagePace } from "@/protocol";
import { useAccounts } from "./api";
import { accountTitle, meterName, tone, toneBar, toneText } from "./labels";

export function paceText(pace: UsagePace): string | null {
  if (pace.burning && pace.runs_out_at !== null && pace.resets_at !== null)
    return t("usage.board.runsOut", {
      when: relative(pace.runs_out_at),
      reset: relative(pace.resets_at),
    });
  if (pace.per_hour !== null && pace.per_hour > 0)
    return t("usage.board.rising", { rate: number(pace.per_hour, 1) });
  return null;
}

function PaceRow({ row, pace }: { row: UsageBoardRow; pace: UsagePace }) {
  const { refresh } = useAccounts();
  const [asking, setAsking] = useState(false);
  const level = tone(pace.percent);
  const note = paceText(pace);
  return (
    <li className="flex flex-col gap-1">
      <div className="flex items-center gap-2 text-sm">
        <span className="flex-1">{meterName(pace.label)}</span>
        {pace.burning && (
          <span className="inline-flex items-center gap-1 rounded bg-fault-wash px-1.5 py-0.5 text-xs font-medium text-fault">
            <Flame aria-hidden className="size-3" />
            {t("usage.board.burning")}
          </span>
        )}
        <span className={cn("font-medium tabular-nums", toneText[level])}>
          {percent(pace.percent / 100)}
        </span>
      </div>
      <div className="h-1.5 overflow-hidden rounded-full bg-surface-sunken">
        <div
          className={cn("h-full rounded-full", toneBar[level])}
          style={{ width: `${Math.min(100, Math.max(0, pace.percent))}%` }}
        />
      </div>
      {note && <span className="text-xs text-ink-muted">{note}</span>}
      {pace.reset_seen_at !== null && (
        <span className="text-xs text-ink-faint">
          {t("usage.board.resetSeen", { when: relative(pace.reset_seen_at) })}
        </span>
      )}
      {pace.reset_due && (
        <div className="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
          {asking ? (
            <>
              <span>{t("usage.board.confirmCheck", { provider: row.provider_name })}</span>
              <Button
                size="xs"
                disabled={refresh.isPending}
                onClick={() => refresh.mutate(row.provider, { onSettled: () => setAsking(false) })}
              >
                {t("usage.board.askNow")}
              </Button>
              <Button size="xs" variant="ghost" onClick={() => setAsking(false)}>
                {t("common.cancel")}
              </Button>
            </>
          ) : (
            <>
              <span>{t("usage.board.resetDue")}</span>
              <Button size="xs" variant="outline" onClick={() => setAsking(true)}>
                {t("usage.board.checkReset")}
              </Button>
            </>
          )}
        </div>
      )}
      {!pace.reset_due && pace.resets_at !== null && (
        <span className="text-xs text-ink-faint">
          {t("usage.meter.resets", { when: relative(pace.resets_at) })}
        </span>
      )}
    </li>
  );
}

/** Each account's fullest meter first, and anything that may run out before it resets. */
export function Board({ rows }: { rows: UsageBoardRow[] }) {
  if (rows.length === 0) return null;
  return (
    <section aria-label={t("usage.board.title")} className="flex flex-col gap-3">
      <div>
        <h2 className="font-medium">{t("usage.board.title")}</h2>
        <p className="text-sm text-ink-muted">{t("usage.board.about")}</p>
      </div>
      <div className="grid gap-3 md:grid-cols-2">
        {rows.map((row) => (
          <div
            key={`${row.provider}/${row.account}`}
            className="flex flex-col gap-3 rounded-lg border border-line p-4"
          >
            <h3 className="text-sm font-medium">{accountTitle(row.provider_name, row.account)}</h3>
            <ul className="flex flex-col gap-3">
              {row.meters.map((p) => (
                <PaceRow key={p.label} row={row} pace={p} />
              ))}
            </ul>
          </div>
        ))}
      </div>
    </section>
  );
}
