import type { FigureSource, ModelCatalog, ModelDetails, ReasoningEffort } from "@/api/types";

const allEfforts: ReasoningEffort[] = ["low", "medium", "high", "xhigh", "max"];

/** A model Ingenious knows nothing about. */
export const noDetails: ModelDetails = {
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

export const shippedCatalog: FigureSource = {
  kind: "catalog",
  name: "Model catalog",
  date: "2026-12-15",
};

/** Claude Opus 5.5 as the shipped catalog lists it. */
export const opusDetails: ModelDetails = {
  ...noDetails,
  context_window: { value: 1_000_000, source: shippedCatalog },
  max_output: { value: 128_000, source: shippedCatalog },
  input_price: { value: 4_000_000, source: shippedCatalog },
  output_price: { value: 20_000_000, source: shippedCatalog },
  cache_read_price: { value: 200_000, source: shippedCatalog },
  tools: { value: true, source: shippedCatalog },
  images: { value: true, source: shippedCatalog },
};

/** A model catalog with two providers, for tests. Stub's models show the other
 * two shapes a model can have: a few efforts, or none. */
export const catalog: ModelCatalog = {
  providers: [
    {
      id: "anthropic",
      name: "Anthropic",
      models: [
        {
          id: "claude-opus-5-5",
          name: "Claude Opus 5.5",
          efforts: allEfforts,
          details: opusDetails,
        },
        {
          id: "claude-sonnet-5-5",
          name: "Claude Sonnet 5.5",
          efforts: allEfforts,
          details: noDetails,
        },
      ],
    },
    {
      id: "stub",
      name: "Stub",
      models: [
        { id: "echo", name: "Echo", efforts: ["low", "high"], details: noDetails },
        { id: "picky", name: "Picky", efforts: ["low", "medium"], details: noDetails },
        { id: "plain", name: "Plain", efforts: [], details: noDetails },
      ],
    },
  ],
  default: { provider: "anthropic", model: "claude-opus-5-5", effort: "high" },
};
