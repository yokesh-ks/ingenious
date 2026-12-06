# Signal log — Product opportunity

External signals classified as "Product opportunity" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-05 — Alibaba Open Code Review: hybrid deterministic+agent code review CLI

**Source:** https://github.com/alibaba/open-code-review
**Category:** 1. Product opportunity

### Summary

Alibaba open-sourced Open Code Review, an AI-powered code review CLI tool that originated as their internal official AI code review assistant. Over two years it served tens of thousands of developers and identified millions of code defects. The tool uses a hybrid architecture: deterministic engineering pipelines handle what must not go wrong (precise file selection, smart file bundling, fine-grained rule matching, external positioning/reflection modules), while an LLM agent handles dynamic decision-making and context retrieval (scenario-tuned prompts, purpose-built toolset). It reads Git diffs, sends changed files to a configurable LLM via an agent with tool-use capabilities, and generates structured review comments with line-level precision. The agent can read full file contents, search the codebase, inspect other changed files for context, and produce deep reviews. Benchmark on 200 real PRs from 50 repos in 10 languages (1,505 issues validated by 80+ senior engineers) shows higher precision and F1 than general-purpose agents, ~1/9 token consumption, with lower recall as a deliberate trade-off. Apache 2.0 licensed, 58.3k stars. Provides skills/plugins for Claude Code, Codex, Cursor, Kimi Code, and Google Antigravity.

### Analysis

Ingenious's PRD §6.1 lists "Code review command (/review) — P1" as a planned feature: "Reviews uncommitted changes, a commit, or a whole branch and returns prioritized findings without changing any files." This signal provides a mature, battle-tested reference implementation of exactly that capability. The hybrid deterministic+agent architecture aligns with Ingenious's principle of "Simplicity first" (Principle VIII) by using engineering logic for hard constraints and agents only for judgment. The multi-agent skill system (Claude Code, Codex, Cursor, etc.) mirrors Ingenious's own agent-agnostic skills framework (Principle VI). No existing Ingenious issue or skill directly addresses code review implementation yet.

### What this means for Ingenious

Study Open Code Review's hybrid architecture and skill system as a reference implementation for Ingenious's P1 code review feature. Consider adopting the deterministic-pipeline + agent pattern for the `/review` command to achieve higher precision with lower token cost. Evaluate whether Ingenious's skill system could integrate with or learn from Open Code Review's multi-agent skill approach.

---
