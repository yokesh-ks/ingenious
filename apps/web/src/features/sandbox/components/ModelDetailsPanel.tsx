import type { ModelDetails } from "@/api/types";
import { formatPrice, formatTokenCount, sourcesOf } from "@/lib/models";

interface ModelDetailsPanelProps {
  details: ModelDetails;
}

/** A model's key figures under the model picker (PRD §6.1 Model details):
 * context limit and input and output prices, with where they came from. */
export default function ModelDetailsPanel({ details }: ModelDetailsPanelProps) {
  const key = [details.context_window, details.input_price, details.output_price];
  const sources = sourcesOf(key);
  return (
    <section aria-label="Model details" className="flex flex-col gap-1 text-xs">
      <dl className="grid grid-cols-3 gap-2">
        <Item label="Context" value={formatTokenCount(details.context_window)} />
        <Item label="Input" value={formatPrice(details.input_price)} />
        <Item label="Output" value={formatPrice(details.output_price)} />
      </dl>
      <p className="text-muted-foreground">
        Prices per million tokens.{" "}
        {sources.length > 0 ? `Source: ${sources.join("; ")}.` : "No source has these figures."}
      </p>
    </section>
  );
}

function Item({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="font-medium tabular-nums">{value}</dd>
    </div>
  );
}
