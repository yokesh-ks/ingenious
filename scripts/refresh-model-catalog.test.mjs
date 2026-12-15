// Tests for refresh-model-catalog.mjs. Run: node --test scripts/
import assert from "node:assert/strict";
import { test } from "node:test";
import { buildCatalog, price } from "./refresh-model-catalog.mjs";

test("a per-token price becomes millionths of a dollar per million tokens", () => {
  assert.equal(price(4e-6), 4_000_000);
  assert.equal(price(7.5e-8), 75_000);
  assert.equal(price(0), 0);
  assert.equal(price(undefined), undefined);
});

test("only shipped providers' chat models are kept, under the id their API takes", () => {
  const upstream = {
    sample_spec: { litellm_provider: "one of …", mode: "chat" },
    "claude-x": {
      litellm_provider: "anthropic",
      mode: "chat",
      max_input_tokens: 200000,
      max_output_tokens: 64000,
      input_cost_per_token: 3e-6,
      output_cost_per_token: 1.5e-5,
      supports_function_calling: true,
    },
    "gemini/gemini-y": { litellm_provider: "gemini", mode: "chat", input_cost_per_token: 0 },
    "text-embed": { litellm_provider: "openai", mode: "embedding", input_cost_per_token: 1e-7 },
    "mistral-z": { litellm_provider: "mistral", mode: "chat", input_cost_per_token: 1e-6 },
    "nvidia_nim/a/b": { litellm_provider: "nvidia_nim" },
  };
  const catalog = buildCatalog(upstream, "2026-12-15");
  assert.equal(catalog.date, "2026-12-15");
  assert.deepEqual(catalog.models.anthropic, {
    "claude-x": {
      context_window: 200000,
      max_output: 64000,
      input_price: 3_000_000,
      output_price: 15_000_000,
      tools: true,
    },
  });
  assert.deepEqual(catalog.models.google, { "gemini-y": { input_price: 0 } });
  assert.deepEqual(catalog.models.openai, {});
  assert.deepEqual(catalog.models.nvidia, {});
  assert.equal(catalog.models.mistral, undefined);
});
