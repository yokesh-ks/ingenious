import type {
  Capability,
  Figure,
  FigureSource,
  ModelCatalog,
  ModelOption,
  ReasoningEffort,
  SessionModel,
} from "@/api/types";
import { type MessageKey, t } from "@/i18n";

const EFFORT_LABELS: Record<ReasoningEffort, MessageKey> = {
  low: "lib.models.effortLow",
  medium: "lib.models.effortMedium",
  high: "lib.models.effortHigh",
  xhigh: "lib.models.effortExtraHigh",
  max: "lib.models.effortMax",
};

export function effortLabel(effort: ReasoningEffort): string {
  return t(EFFORT_LABELS[effort]);
}

/** The effort to use when moving to `model`: the current one if it is offered,
 * else the usual default, else the model's first. A model with no effort
 * setting keeps the value, which is then never sent. */
export function fitEffort(
  model: Pick<ModelOption, "efforts">,
  effort: ReasoningEffort,
): ReasoningEffort {
  if (model.efforts.length === 0 || model.efforts.includes(effort)) return effort;
  return model.efforts.includes("high") ? "high" : model.efforts[0];
}

/** Display names for a session's model, falling back to the raw ids. `effort`
 * is null when the session's model does not offer that effort. */
export function describeModel(model: SessionModel, catalog: ModelCatalog | null) {
  const provider = catalog?.providers.find((p) => p.id === model.provider);
  const found = provider?.models.find((m) => m.id === model.model);
  return {
    provider: provider?.name ?? model.provider,
    model: found?.name ?? model.model,
    effort: found && !found.efforts.includes(model.effort) ? null : effortLabel(model.effort),
  };
}

/** Shown for a figure Ingenious does not know, which is never zero or free. */
const unknown = () => t("lib.models.unknown");

/** A token count such as a context limit: "200K tokens", "1M tokens". */
export function formatTokenCount(figure: Figure | null): string {
  if (!figure) return unknown();
  const short = new Intl.NumberFormat("en", { notation: "compact" }).format(figure.value);
  return t("lib.models.tokens", { count: short });
}

/** A price per million tokens, stored in millionths of a dollar: "$3.00",
 * "$0.075", or "Free" for a real zero. */
export function formatPrice(figure: Figure | null): string {
  if (!figure) return unknown();
  if (figure.value === 0) return t("lib.models.free");
  const dollars = figure.value / 1_000_000;
  return `$${dollars.toLocaleString("en", { minimumFractionDigits: 2, maximumFractionDigits: 6 })}`;
}

/** Whether a model supports something: "Yes", "No" or "Unknown". */
export function formatCapability(capability: Capability | null): string {
  if (!capability) return unknown();
  return capability.value ? t("common.yes") : t("common.no");
}

/** A figure's source as the user reads it: its name and, when known, its date. */
export function describeSource(source: FigureSource): string {
  const name = source.kind === "user" ? t("lib.models.enteredByYou") : source.name;
  return source.date ? t("lib.models.sourceDate", { name, date: source.date }) : name;
}

/** The distinct sources of `figures`, in order, as {@link describeSource}
 * words them. */
export function sourcesOf(figures: (Figure | Capability | null)[]): string[] {
  const seen = new Set<string>();
  for (const figure of figures) {
    if (figure) seen.add(describeSource(figure.source));
  }
  return [...seen];
}
