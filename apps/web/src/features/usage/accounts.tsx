import { Link } from "@tanstack/react-router";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { money, number, percent, relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import type { UsageAccount, UsageMeter } from "@/protocol";
import {
  accountTitle,
  balanceName,
  kindName,
  meterName,
  tone,
  toneBar,
  toneLabel,
  toneText,
} from "./labels";

/** The highest meter reading across every account, if any reports one. */
export function worst(accounts: UsageAccount[]): number | null {
  const all = accounts.flatMap((a) => a.report?.meters.map((m) => m.percent) ?? []);
  return all.length === 0 ? null : Math.max(...all);
}

export function MeterBar({ meter }: { meter: UsageMeter }) {
  const level = tone(meter.percent);
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-baseline gap-2 text-sm">
        <span className="flex-1">{meterName(meter.label)}</span>
        <span className={cn("font-medium tabular-nums", toneText[level])}>
          {percent(meter.percent / 100)}
        </span>
      </div>
      <div
        role="meter"
        aria-label={meterName(meter.label)}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(meter.percent)}
        className="h-1.5 overflow-hidden rounded-full bg-surface-sunken"
      >
        <div
          className={cn("h-full rounded-full", toneBar[level])}
          style={{ width: `${Math.min(100, Math.max(0, meter.percent))}%` }}
        />
      </div>
      {meter.resets_at !== null && (
        <span className="text-xs text-ink-faint">
          {t("usage.meter.resets", { when: relative(meter.resets_at) })}
        </span>
      )}
    </div>
  );
}

export function Summary({ accounts }: { accounts: UsageAccount[] }) {
  const high = worst(accounts);
  const level = high === null ? null : tone(high);
  return (
    <section
      aria-label={t("usage.page.summary")}
      className="flex flex-col gap-1 rounded-lg border border-line p-4"
    >
      <span className="text-xs text-ink-muted">{t("usage.page.summary")}</span>
      {high === null || level === null ? (
        <span className="text-sm text-ink-muted">
          {accounts.some((a) => a.configured)
            ? t("usage.page.noMeters")
            : t("usage.page.noneConfigured")}
        </span>
      ) : (
        <span className="flex items-baseline gap-3">
          <span className={cn("text-3xl font-medium tabular-nums", toneText[level])}>
            {percent(high / 100)}
          </span>
          <span className="text-sm text-ink-muted">{toneLabel(level)}</span>
        </span>
      )}
    </section>
  );
}

export function AccountCard({ account }: { account: UsageAccount }) {
  const report = account.report;
  return (
    <Card>
      <CardHeader className="flex flex-row items-center gap-2">
        <CardTitle className="flex-1 text-sm">
          {accountTitle(account.provider_name, account.account)}
        </CardTitle>
        <Badge variant="secondary">{kindName(account.kind)}</Badge>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {!account.configured ? (
          <p className="text-sm text-ink-muted">
            {t("usage.account.noKey")}{" "}
            <Link
              to="/settings/$section"
              params={{ section: "providers" }}
              className="text-cobalt underline-offset-2 hover:underline"
            >
              {t("usage.account.addKey")}
            </Link>
          </p>
        ) : report ? (
          <>
            {report.meters.map((m) => (
              <MeterBar key={m.label} meter={m} />
            ))}
            {report.balances.length > 0 && (
              <dl className="grid grid-cols-2 gap-x-3 gap-y-1 text-sm">
                {report.balances.map((b) => (
                  <div key={`${b.label}-${b.currency}`} className="contents">
                    <dt className="text-ink-muted">{balanceName(b.label)}</dt>
                    <dd className="text-right tabular-nums">{money(b.amount, b.currency)}</dd>
                  </div>
                ))}
              </dl>
            )}
            <div className="flex flex-wrap gap-x-3 text-xs text-ink-muted">
              {report.requests !== null && (
                <span>
                  {tn("usage.account.requests", report.requests, {
                    count: number(report.requests),
                  })}
                </span>
              )}
              {report.tokens !== null && (
                <span>
                  {tn("usage.account.tokens", report.tokens, { count: number(report.tokens) })}
                </span>
              )}
              <span>{t("usage.account.updated", { when: relative(report.fetched_at) })}</span>
            </div>
          </>
        ) : (
          <p className="text-sm text-ink-muted">{t("usage.account.notYet")}</p>
        )}
        {account.last_error && (
          <p className="text-sm text-fault">
            {t("usage.account.lastError", { error: account.last_error })}
          </p>
        )}
        {account.configured && account.next_poll_at !== null && (
          <span className="text-xs text-ink-faint">
            {t("usage.account.nextCheck", { when: relative(account.next_poll_at) })}
          </span>
        )}
      </CardContent>
    </Card>
  );
}
