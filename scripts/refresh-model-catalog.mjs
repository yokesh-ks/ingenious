#!/usr/bin/env node
/**
 * refresh-model-catalog.mjs
 *
 * Rebuilds the model catalog that ships with Ingenious (PRD §6.1 Model
 * details, ADR 0018) from LiteLLM's openly licensed model list. Keeps only the
 * chat models of the providers Ingenious ships that have a figure, and only
 * the figures the picker shows, so the file stays small. Ingenious never downloads the
 * catalog itself: run this by hand, review the diff and commit it.
 *
 * Usage:
 *   node scripts/refresh-model-catalog.mjs              # download and rewrite
 *   node scripts/refresh-model-catalog.mjs <file.json>  # build from a saved copy
 *
 * Prices are whole numbers of millionths of a US dollar per million tokens
 * (so $0.075 per million tokens is 75000), because the server's model types
 * compare with `Eq`, which floating point numbers do not have.
 */

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "server", "crates", "agent", "catalog", "models.json");

export const SOURCE_NAME = "LiteLLM model catalog";
export const SOURCE_URL =
  "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

/** Ingenious provider id → LiteLLM's `litellm_provider`. */
export const PROVIDERS = {
  anthropic: "anthropic",
  deepseek: "deepseek",
  google: "gemini",
  nvidia: "nvidia_nim",
  openai: "openai",
  openrouter: "openrouter",
  vercel: "vercel_ai_gateway",
};

/** A per-token price in US dollars as millionths of a dollar per million tokens. */
export function price(perToken) {
  return typeof perToken === "number" && perToken >= 0 ? Math.round(perToken * 1e12) : undefined;
}

function count(value) {
  return Number.isInteger(value) && value > 0 ? value : undefined;
}

function flag(value) {
  return typeof value === "boolean" ? value : undefined;
}

/** One LiteLLM entry as the figures Ingenious keeps; unknown figures left out. */
export function figures(entry) {
  const out = {
    context_window: count(entry.max_input_tokens),
    max_output: count(entry.max_output_tokens),
    input_price: price(entry.input_cost_per_token),
    output_price: price(entry.output_cost_per_token),
    cache_read_price: price(entry.cache_read_input_token_cost),
    cache_write_price: price(entry.cache_creation_input_token_cost),
    tools: flag(entry.supports_function_calling),
    images: flag(entry.supports_vision),
    reasoning: flag(entry.supports_reasoning),
  };
  return Object.fromEntries(Object.entries(out).filter(([, v]) => v !== undefined));
}

/** The model id a provider's API takes: LiteLLM prefixes some keys with its
 * provider name, such as `gemini/gemini-3.8-flash`. */
function modelId(key, litellmProvider) {
  const prefix = `${litellmProvider}/`;
  return key.startsWith(prefix) ? key.slice(prefix.length) : key;
}

/** The shipped catalog built from LiteLLM's list, dated `date` (YYYY-MM-DD). */
export function buildCatalog(upstream, date) {
  const models = {};
  for (const [ours, theirs] of Object.entries(PROVIDERS)) {
    const list = {};
    const keys = Object.keys(upstream)
      .filter((key) => {
        const entry = upstream[key];
        // A missing mode is a model LiteLLM has not classified yet.
        return entry?.litellm_provider === theirs && (entry.mode ?? "chat") === "chat";
      })
      .sort();
    for (const key of keys) {
      const id = modelId(key, theirs);
      const kept = figures(upstream[key]);
      if (Object.keys(kept).length === 0) continue;
      // The prefixed and bare keys can both name one model; keep the fuller.
      if (Object.keys(kept).length > Object.keys(list[id] ?? {}).length) list[id] = kept;
    }
    models[ours] = Object.fromEntries(Object.keys(list).sort().map((id) => [id, list[id]]));
  }
  return { source: SOURCE_NAME, url: SOURCE_URL, date, license: "MIT", models };
}

async function main(argv) {
  const [file] = argv;
  const text = file
    ? readFileSync(file, "utf8")
    : await fetch(SOURCE_URL).then((r) => {
        if (!r.ok) throw new Error(`download failed: HTTP ${r.status}`);
        return r.text();
      });
  const date = new Date().toISOString().slice(0, 10);
  const catalog = buildCatalog(JSON.parse(text), date);
  writeFileSync(OUT, `${JSON.stringify(catalog, null, 1)}\n`);
  const total = Object.values(catalog.models).reduce((n, m) => n + Object.keys(m).length, 0);
  console.log(`wrote ${total} models to ${OUT}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exit(1);
  });
}
