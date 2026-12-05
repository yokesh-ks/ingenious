# Signal log

External signals that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-05 — Market / ecosystem signal

**Source:** https://github.com/awesomic/awesomic *(via https://lnkd.in/gbrUAWB3)*
**Category:** 8. Market / ecosystem signal

### Summary

Awesomic open-sourced their internal AI workspace after 7 years of use by a ~100-person team across 4,000 companies and 50,000 projects. It is an "agents + humans = super intelligence" platform combining chats, projects, files, calls, 1,500+ integrations/skills/AI workflows, with cloud, mobile, and desktop apps. The core is MIT licensed; enterprise features live in `ee/` folders under a separate license. The stack is Bun (backend), React + Vite + Tailwind (frontend), with an AGENTS.md for coding agents and a skill system for installation. Self-hosting uses Docker with a setup script. The product positions itself as "sovereign AI" — any model, no vendor lock-in, private.

### Analysis

Awesomic is a direct competitor in the "agent harness" space that Ingenious's PRD §1 describes: a web-native coding harness with agent + web UI launched via `npx`. Key overlaps: both target agent + human collaboration, both use React/Tailwind stacks, both have skill systems, both offer self-hosting. Differences: Awesomic is a broader "AI workspace" (landing pages, decks, videos, images) not just coding; it ships desktop/mobile apps (Ingenious PRD §3 non-goals: "A desktop application. Ingenious is web-only"); it has 1,500+ integrations vs Ingenious's planned MCP tools (P1); it has a cloud with expert marketplace. Awesomic's MIT core + enterprise split mirrors a common open-core model. No Ingenious issue or PRD section addresses competitive positioning — Principle VII forbids naming competitors in product docs.

### What this means for Ingenious

Log only — no issue (Principle VII: market/ecosystem signals must never appear in product docs). Track Awesomic's adoption and feature velocity as context for Ingenious's roadmap prioritization, especially around P1 MCP tools, P1 subagents, and P2 skills/hooks. The open-core licensing model and skill installation pattern are worth noting for Ingenious's own launcher and skill system design.

---

## 2026-12-05 — Agent skill opportunity

**Source:** https://github.com/elayadesign/ai-design-skills/tree/main/skills/landing-page-design *(via https://lnkd.in/driyFCqM)*
**Category:** 3. Agent skill opportunity

### Summary

Elaya Design open-sourced a `landing-page-design` skill that provides a complete system for building high-converting landing pages. The skill has two halves: Part A covers strategy and structure (intake questions, page structure with required above-the-fold elements, mid-page argument sections, bottom objection handling, layout selection across four types, conversion rules, copywriting formulas, build order, and SEO/AEO guidance). Part B is a non-negotiable visual system with strict typography rules (Geist/Manrope/Poppins only, no Inter/Roboto, no italics, no ultra-bold, type scale locked to Tailwind steps, named text styles), spacing, corner radius, backgrounds, hero layout, icons, and motion tokens. The skill is designed to be consulted for ANY landing page, marketing site, web UI, page section, component, or prototype. The LinkedIn post demonstrates using Wispr Flow voice input to answer the skill's intake questions conversationally.

### Analysis

Ingenious has a `web-design-guidelines` skill that reviews `apps/web/src/` against Vercel Web Interface Guidelines and Ingenious stack conventions (Tailwind, Shadcn UI, Biome, feature structure, ADRs 0002/0009/0010/0013). The `landing-page-design` skill is more comprehensive — it covers strategy, copywriting, conversion psychology, and a complete visual token system, not just code review guidelines. No existing Ingenious skill provides the intake-to-design pipeline or the strict visual token system this skill defines. The skill is MIT licensed (per the repo's LICENSE file) and would need its license preserved if adapted/vendored.

### What this means for Ingenious

Evaluate whether to vendor or adapt the `landing-page-design` skill as a new project skill under `.agents/skills/` to provide a complete design system for Ingenious's web UI work (landing pages, marketing components, dashboard prototypes). If adopted, it would complement the existing `web-design-guidelines` skill by adding the strategic/intake layer and the strict visual token system. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-05 — Product opportunity

**Source:** https://github.com/alibaba/open-code-review *(via https://lnkd.in/drx9mFbB)*
**Category:** 1. Product opportunity

### Summary

Alibaba open-sourced Open Code Review, an AI-powered code review CLI tool that originated as their internal official AI code review assistant. Over two years it served tens of thousands of developers and identified millions of code defects. The tool uses a hybrid architecture: deterministic engineering pipelines handle what must not go wrong (precise file selection, smart file bundling, fine-grained rule matching, external positioning/reflection modules), while an LLM agent handles dynamic decision-making and context retrieval (scenario-tuned prompts, purpose-built toolset). It reads Git diffs, sends changed files to a configurable LLM via an agent with tool-use capabilities, and generates structured review comments with line-level precision. The agent can read full file contents, search the codebase, inspect other changed files for context, and produce deep reviews. Benchmark on 200 real PRs from 50 repos in 10 languages (1,505 issues validated by 80+ senior engineers) shows higher precision and F1 than general-purpose agents, ~1/9 token consumption, with lower recall as a deliberate trade-off. Apache 2.0 licensed, 58.3k stars. Provides skills/plugins for Claude Code, Codex, Cursor, Kimi Code, and Google Antigravity.

### Analysis

Ingenious's PRD §6.1 lists "Code review command (/review) — P1" as a planned feature: "Reviews uncommitted changes, a commit, or a whole branch and returns prioritized findings without changing any files." This signal provides a mature, battle-tested reference implementation of exactly that capability. The hybrid deterministic+agent architecture aligns with Ingenious's principle of "Simplicity first" (Principle VIII) by using engineering logic for hard constraints and agents only for judgment. The multi-agent skill system (Claude Code, Codex, Cursor, etc.) mirrors Ingenious's own agent-agnostic skills framework (Principle VI). No existing Ingenious issue or skill directly addresses code review implementation yet.

### What this means for Ingenious

Study Open Code Review's hybrid architecture and skill system as a reference implementation for Ingenious's P1 code review feature. Consider adopting the deterministic-pipeline + agent pattern for the `/review` command to achieve higher precision with lower token cost. Evaluate whether Ingenious's skill system could integrate with or learn from Open Code Review's multi-agent skill approach.

---