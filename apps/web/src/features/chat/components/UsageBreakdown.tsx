import type { Usage } from "@/api/types";
import { t } from "@/i18n";
import { formatTokens } from "../model/format";

/** Each bucket of a token usage, as the provider reported it. */
export default function UsageBreakdown({ usage }: { usage: Usage }) {
  return (
    <dl className="grid grid-cols-[auto_auto] gap-x-3 tabular-nums">
      <dt>{t("chat.usageBreakdown.input")}</dt>
      <dd>{formatTokens(usage.input)}</dd>
      <dt>{t("chat.usageBreakdown.output")}</dt>
      <dd>{formatTokens(usage.output)}</dd>
      <dt>{t("chat.usageBreakdown.cacheRead")}</dt>
      <dd>{formatTokens(usage.cache_read)}</dd>
      <dt>{t("chat.usageBreakdown.cacheWrite")}</dt>
      <dd>{formatTokens(usage.cache_write)}</dd>
    </dl>
  );
}
