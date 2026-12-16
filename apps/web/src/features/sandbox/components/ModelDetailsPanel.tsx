import { ChevronRightIcon } from "lucide-react";
import type { ModelDetails } from "@/api/types";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { t } from "@/i18n";
import { formatCapability, formatPrice, formatTokenCount, sourcesOf } from "@/lib/models";

interface ModelDetailsPanelProps {
  details: ModelDetails;
}

/** A model's figures under the model picker (PRD §6.1 Model details): its
 * context limit and input and output prices, with where they came from, and
 * a collapsed Advanced section for the rest. */
export default function ModelDetailsPanel({ details }: ModelDetailsPanelProps) {
  const key = [details.context_window, details.input_price, details.output_price];
  const advanced = [
    details.max_output,
    details.cache_read_price,
    details.cache_write_price,
    details.tools,
    details.images,
    details.reasoning,
  ];
  return (
    <section
      aria-label={t("sandbox.modelDetailsPanel.modelDetails")}
      className="flex flex-col gap-1 text-xs"
    >
      <dl className="grid grid-cols-3 gap-2">
        <Item
          label={t("sandbox.modelDetailsPanel.context")}
          value={formatTokenCount(details.context_window)}
        />
        <Item
          label={t("sandbox.modelDetailsPanel.input")}
          value={formatPrice(details.input_price)}
        />
        <Item
          label={t("sandbox.modelDetailsPanel.output")}
          value={formatPrice(details.output_price)}
        />
      </dl>
      <Sources figures={key} />
      <Collapsible>
        <CollapsibleTrigger className="group flex items-center gap-1 rounded-sm text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <ChevronRightIcon
            aria-hidden
            className="size-3 transition-transform group-data-[state=open]:rotate-90"
          />
          {t("sandbox.modelDetailsPanel.advanced")}
        </CollapsibleTrigger>
        <CollapsibleContent className="flex flex-col gap-1 pt-1">
          <dl className="grid grid-cols-3 gap-2">
            <Item
              label={t("sandbox.modelDetailsPanel.maxOutput")}
              value={formatTokenCount(details.max_output)}
            />
            <Item
              label={t("sandbox.modelDetailsPanel.cacheRead")}
              value={formatPrice(details.cache_read_price)}
            />
            <Item
              label={t("sandbox.modelDetailsPanel.cacheWrite")}
              value={formatPrice(details.cache_write_price)}
            />
            <Item
              label={t("sandbox.modelDetailsPanel.tools")}
              value={formatCapability(details.tools)}
            />
            <Item
              label={t("sandbox.modelDetailsPanel.images")}
              value={formatCapability(details.images)}
            />
            <Item
              label={t("sandbox.modelDetailsPanel.reasoningEffort")}
              value={formatCapability(details.reasoning)}
            />
          </dl>
          <Sources figures={advanced} />
        </CollapsibleContent>
      </Collapsible>
    </section>
  );
}

function Sources({ figures }: { figures: Parameters<typeof sourcesOf>[0] }) {
  const sources = sourcesOf(figures);
  return (
    <p className="text-muted-foreground">
      {t("sandbox.modelDetailsPanel.pricesPerMillionTokens")}{" "}
      {sources.length > 0
        ? t("sandbox.modelDetailsPanel.source", { sources: sources.join("; ") })
        : t("sandbox.modelDetailsPanel.noSourceHasTheseFigures")}
    </p>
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
