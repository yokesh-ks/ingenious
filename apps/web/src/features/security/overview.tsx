import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { number, relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import type { SecurityOverview, SeverityCounts } from "@/protocol";
import { SEVERITIES, useOverview } from "./api";
import { severityDot, severityLabel } from "./labels";

export const total = (c: SeverityCounts) => c.critical + c.high + c.medium + c.low + c.info;
export const isEmpty = (o: SecurityOverview) =>
  o.scans === 0 && total(o.findings) === 0 && total(o.threats) === 0;

/** Open findings by severity, open threats and scans. */
export function Overview() {
  const overview = useOverview();
  const seen = overview.data;
  if (overview.error)
    return (
      <p role="alert" className="text-sm text-fault">
        {overview.error.message}
      </p>
    );
  if (!seen)
    return (
      <p role="status" className="text-sm text-ink-muted">
        {t("common.loading")}
      </p>
    );
  return (
    <div className="flex flex-col gap-4">
      <section aria-label={t("security.overview.findings")} className="flex flex-col gap-2">
        <h3 className="font-medium">
          {tn("security.overview.openFindings", total(seen.findings))}
        </h3>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
          {SEVERITIES.map((s) => (
            <div key={s} className="flex flex-col gap-1 rounded-lg border border-line p-3">
              <span className="flex items-center gap-1.5 text-xs text-ink-muted">
                <span aria-hidden className={cn("size-2 rounded-full", severityDot(s))} />
                {severityLabel(s)}
              </span>
              <span className="text-2xl font-medium tabular-nums">{number(seen.findings[s])}</span>
            </div>
          ))}
        </div>
      </section>
      <div className="grid gap-3 sm:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">{t("security.overview.threats")}</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-1">
            <span className="text-2xl font-medium tabular-nums">{number(total(seen.threats))}</span>
            <span className="text-xs text-ink-muted">
              {tn("security.overview.criticalThreats", seen.threats.critical + seen.threats.high)}
            </span>
          </CardContent>
        </Card>
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">{t("security.overview.scans")}</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-1">
            <span className="text-2xl font-medium tabular-nums">{number(seen.scans)}</span>
            <span className="text-xs text-ink-muted">
              {seen.last_scan_at === null
                ? t("security.overview.noScanYet")
                : t("security.overview.lastScan", { when: relative(seen.last_scan_at) })}
            </span>
          </CardContent>
        </Card>
      </div>
      {isEmpty(seen) && (
        <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
          {t("security.empty.overview")}
        </p>
      )}
    </div>
  );
}
