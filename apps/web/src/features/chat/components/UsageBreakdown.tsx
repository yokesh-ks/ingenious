import type { Usage } from "@/api/types";
import { formatTokens } from "../model/format";

/** Each bucket of a token usage, as the provider reported it. */
export default function UsageBreakdown({ usage }: { usage: Usage }) {
  return (
    <dl className="grid grid-cols-[auto_auto] gap-x-3 tabular-nums">
      <dt>Input</dt>
      <dd>{formatTokens(usage.input)}</dd>
      <dt>Output</dt>
      <dd>{formatTokens(usage.output)}</dd>
      <dt>Cache read</dt>
      <dd>{formatTokens(usage.cache_read)}</dd>
      <dt>Cache write</dt>
      <dd>{formatTokens(usage.cache_write)}</dd>
    </dl>
  );
}
