# 0018. Ship a model catalog derived from LiteLLM's model list

- **Status:** Proposed
- **Date:** 2026-12-15
- **PRD:** §6.1 Model details, §6.1 Models and reasoning effort
- **Issue:** #139 (epic #137)

## Context

PRD §6.1 Model details has the model picker show a model's context limit,
input and output prices, maximum output, cache prices and capabilities,
"from a catalog that ships with Ingenious", each with its source and date.
Ingenious does not download a catalog at runtime (decision of 2026-11-07 on
#124). The catalog must be openly licensed, cover the providers Ingenious
ships (Anthropic, DeepSeek, Google, NVIDIA, OpenAI, OpenRouter and Vercel AI
Gateway), stay small, and be easy to refresh by hand.

## Decision

Ship `server/crates/agent/catalog/models.json`, built from LiteLLM's
`model_prices_and_context_window.json` (MIT, Copyright (c) 2023 Berri AI),
with LiteLLM's licence beside it and an entry in `NOTICE`. The file keeps only
the chat models of the shipped providers, under the model id each provider's
API takes, and only these figures: context limit, maximum output, input,
output, cache read and cache write prices, and support for tools, images and
reasoning. It records the source's name, URL and the day it was taken, which
the picker shows as the figure's source and date.

Prices are stored as whole numbers of millionths of a US dollar per million
tokens, because the server's `ModelInfo` derives `Eq`. A figure the catalog
omits stays unknown; a listed price of zero means free.

`scripts/refresh-model-catalog.mjs` downloads the upstream file from
`raw.githubusercontent.com` (or reads a saved copy), rebuilds the shipped file
and dates it. A maintainer runs it, reviews the diff and commits it. The
server embeds the file with `include_str!`, so no new dependency is added.

## Alternatives considered

### The models.dev catalog

- Pros: MIT; lists the gateways' own model ids; already used to curate the
  shipped model lists.
- Cons: its built `api.json` is served from a host this project's build
  network does not reach, and its source is one TOML file per model with
  inheritance between them, so a refresh needs a TOML parser and many
  requests.
- Rejected because: a single JSON file is simpler to refresh and review.

### Hand-maintained figures in the provider table

- Pros: no third-party material.
- Cons: every price change is a manual edit across many models, with no
  source or date to show.
- Rejected because: the PRD asks for a sourced, dated catalog.

### Download a catalog at runtime

- Rejected because: the 2026-11-07 decision on #124 rules it out.

## Consequences

- LiteLLM lists few gateway models under the ids OpenRouter and Vercel AI
  Gateway serve; those show "Unknown" until the gateway's own model list
  supplies figures (#141).
- Figures are only as current as the last refresh; the picker shows the date.
- Figures from a provider's model list or the user take priority over the
  catalog's, figure by figure.
