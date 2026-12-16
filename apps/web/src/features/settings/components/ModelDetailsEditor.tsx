import { useId, useState } from "react";
import type { Capability, Figure, FigureSource, ModelDetails } from "@/api/types";
import { Input } from "@/components/ui/input";
import { selectClass } from "@/features/sandbox/components/ModelFields";
import { t } from "@/i18n";
import { describeSource } from "@/lib/models";

type NumberKey =
  | "context_window"
  | "max_output"
  | "input_price"
  | "output_price"
  | "cache_read_price"
  | "cache_write_price";
type FlagKey = "tools" | "images" | "reasoning";

const NUMBERS: { key: NumberKey; label: string; price: boolean }[] = [
  {
    key: "context_window",
    get label() {
      return t("settings.modelDetail.contextLimitTokens");
    },
    price: false,
  },
  {
    key: "max_output",
    get label() {
      return t("settings.modelDetail.maximumOutputTokens");
    },
    price: false,
  },
  {
    key: "input_price",
    get label() {
      return t("settings.modelDetail.inputPricePerMillionTokens");
    },
    price: true,
  },
  {
    key: "output_price",
    get label() {
      return t("settings.modelDetail.outputPricePerMillionTokens");
    },
    price: true,
  },
  {
    key: "cache_read_price",
    get label() {
      return t("settings.modelDetail.cacheReadPricePerMillion");
    },
    price: true,
  },
  {
    key: "cache_write_price",
    get label() {
      return t("settings.modelDetail.cacheWritePricePerMillion");
    },
    price: true,
  },
];

const FLAGS: { key: FlagKey; label: string }[] = [
  {
    key: "tools",
    get label() {
      return t("settings.modelDetail.tools");
    },
  },
  {
    key: "images",
    get label() {
      return t("settings.modelDetail.images");
    },
  },
  {
    key: "reasoning",
    get label() {
      return t("settings.modelDetail.reasoningEffort");
    },
  },
];

export const EMPTY_DETAILS: ModelDetails = {
  context_window: null,
  max_output: null,
  input_price: null,
  output_price: null,
  cache_read_price: null,
  cache_write_price: null,
  tools: null,
  images: null,
  reasoning: null,
};

/** A value the user typed; the server names it theirs and dates it on save. */
const ENTERED: FigureSource = { kind: "user", name: "You", date: null };

/** A stored figure as the form shows it: dollars for a price, else tokens. */
function toText(figure: Figure | null, price: boolean): string {
  if (!figure) return "";
  return price ? String(figure.value / 1_000_000) : String(figure.value);
}

/** What the user typed as a stored figure value; `null` for a blank, and
 * `undefined` for text that is not a valid figure. */
function parse(text: string, price: boolean): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const number = Number(trimmed);
  if (!Number.isFinite(number) || number < 0) return undefined;
  if (price) return Math.round(number * 1_000_000);
  return Number.isInteger(number) && number > 0 ? number : undefined;
}

/** The details the user can enter for a custom provider's model (PRD §6.2
 * Settings): its context limit, prices and capabilities. A blank field
 * clears that figure. */
export default function ModelDetailsEditor({
  label,
  details,
  onChange,
}: {
  label: string;
  details: ModelDetails | undefined;
  onChange: (details: ModelDetails | undefined) => void;
}) {
  const current = details ?? EMPTY_DETAILS;
  const id = useId();
  const [texts, setTexts] = useState<Record<NumberKey, string>>(() => {
    const out = {} as Record<NumberKey, string>;
    for (const { key, price } of NUMBERS) out[key] = toText(current[key], price);
    return out;
  });

  function update(next: ModelDetails) {
    const empty = Object.values(next).every((v) => v === null);
    onChange(empty ? undefined : next);
  }

  function changeNumber(key: NumberKey, price: boolean, text: string) {
    setTexts((t) => ({ ...t, [key]: text }));
    const value = parse(text, price);
    if (value === undefined) return;
    update({ ...current, [key]: value === null ? null : { value, source: ENTERED } });
  }

  function changeFlag(key: FlagKey, choice: string) {
    const flag: Capability | null =
      choice === "" ? null : { value: choice === "yes", source: ENTERED };
    update({ ...current, [key]: flag });
  }

  return (
    <fieldset aria-label={label} className="grid gap-2 @lg:grid-cols-2">
      {NUMBERS.map(({ key, label: name, price }) => {
        const invalid = parse(texts[key], price) === undefined;
        return (
          <div key={key} className="flex flex-col gap-1 text-xs">
            <label htmlFor={`${id}-${key}`}>{name}</label>
            <Input
              id={`${id}-${key}`}
              inputMode="decimal"
              placeholder={t("settings.modelDetailsEditor.unknown")}
              value={texts[key]}
              aria-invalid={invalid || undefined}
              onChange={(e) => changeNumber(key, price, e.target.value)}
            />
            <SourceNote figure={current[key]} />
          </div>
        );
      })}
      {FLAGS.map(({ key, label: name }) => {
        const flag = current[key];
        return (
          <label key={key} className="flex flex-col gap-1 text-xs">
            {name}
            <select
              className={selectClass}
              value={flag === null ? "" : flag.value ? "yes" : "no"}
              onChange={(e) => changeFlag(key, e.target.value)}
            >
              <option value="">{t("settings.modelDetailsEditor.unknown")}</option>
              <option value="yes">{t("common.yes")}</option>
              <option value="no">{t("common.no")}</option>
            </select>
            <SourceNote figure={flag} />
          </label>
        );
      })}
    </fieldset>
  );
}

function SourceNote({ figure }: { figure: Figure | Capability | null }) {
  if (!figure || (figure.source.kind === "user" && !figure.source.date)) return null;
  return <span className="text-muted-foreground">{describeSource(figure.source)}</span>;
}
