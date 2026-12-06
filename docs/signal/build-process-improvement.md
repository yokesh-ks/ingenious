# Signal log — Build process improvement

External signals classified as "Build process improvement" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-06 — Spotify Shunt: 90% token cost reduction via cheap-model file reading and hook enforcement

**Source:** https://github.com/spotify/portal-ai-plugins/tree/main/plugins/shunt
**Category:** 2. Build process improvement

### Summary

Spotify open-sourced Shunt, a plugin for their Portal AI platform that cut Claude Code token costs by 90%. Shunt works by: (1) routing bulk file reads to a cheaper model (Gemini 2.5 Flash, now Gemini 4 Hydrogen) that summarizes files into bullet points — reducing one source+test pair from 75,990 to 4,148 tokens for the main agent; (2) using a code-writer that copies patterns from existing files to generate boilerplate directly to disk, so the main agent never reads or pays for generated code; (3) enforcing the rule with a pre-execution hook that blocks any full file read over 350 lines before it happens. The cheap model has limits (missed a subtle thread-safety bug), so debugging, edits, and architecture decisions stay with the expensive model. Shunt runs on Spotify Portal with AiKA and the hook-and-worker setup is portable to any Claude Code project.

### Analysis

This signal directly relates to Ingenious's agent hooks system (`.claude/hooks/`, `docs/process/agent-hooks.md`) and agent permission policy (`docs/process/agent-permissions.md`). Ingenious already has pre-execution hooks for commit guard, main-branch guard, bypass guard, branch-drift, CI-gate, and verify gate — the Shunt pattern of "hook blocks expensive operation, routes to cheaper alternative" is a new hook category Ingenious doesn't yet have. The 350-line threshold and cheap-model delegation could be implemented as a new hook (e.g., `read-guard.sh`) that intercepts `Read`/`Glob`/`Grep` tool calls over a size threshold and delegates to a cheaper model via the provider adapter system (PRD §6.1). The code-writer pattern aligns with Ingenious's subagent capability (PRD §6.1 P1 "Subagents") — a dedicated "boilerplate writer" subagent could generate code from patterns without the main agent context cost. No existing Ingenious issue addresses token-cost optimization hooks or cheap-model delegation for file reads.

### What this means for Ingenious

Draft a chore issue to explore adding a "read-guard" hook to `.claude/hooks/` that blocks large file reads (>350 lines) and delegates to a cheaper model via the provider adapter system, plus evaluate a "boilerplate-writer" subagent pattern for generated code. This would reduce token costs for Ingenious's own agent sessions and could be a reusable pattern for other agents via the agent-agnostic hook specification.

**Action taken:** Created chore issue #346: "chore(process): explore token-cost optimization hooks (read-guard, boilerplate-writer)"

---

## 2026-12-06 — Spec-Driven Development: Rule, Test, Plan, Check (AI Engineer course)

**Source:** https://theaiengineer.substack.com/p/what-is-spec-driven-development
**Category:** 2. Build process improvement

### Summary

The AI Engineer (Substack) published "Spec-Driven Development: Rule, Test, Plan, Check" — the first of an 8-lesson free course in partnership with Google Antigravity. The course teaches building an LLM gateway using Spec-Driven Development: (1) write a spec with numbered rules before any code, (2) write one failing test per spec rule, (3) have the agent produce a plan and review it against the spec before coding, (4) use a verification script (`scripts/verify.sh`) that blocks 4 shortcuts: editing tests to pass, adding conftest.py outside tests/, changing test reporting, and faking passing runs. The article demonstrates how a one-sentence prompt to an agent produced 2,043 lines and 19 passing tests that missed critical cache rules (caching cut-off answers, misfiling retried answers). The spec-driven approach caught these via plan review (one comment fixed a bug no test caught) and the verification script. The course repo contains 52 tests for 278-line spec; all fail initially by design.

### Analysis

This signal directly validates Ingenious's Principle II ("Spec before code") and Principle III ("Evidence over claims"). The methodology maps to Ingenious's existing workflow: `pdd` workflow of `agent-sop` produces specs and plans; `verify-before-done` requires fresh command output before claiming done; `change-review` reviews plans before code. The course's verification script (`scripts/verify.sh`) is analogous to Ingenious's `verify-before-done` skill and git hooks. The plan-review-before-code pattern matches `change-review` request mode. No existing Ingenious issue addresses formalizing spec-driven development as a taught/practiced methodology for contributors, though the principles encode it. The course's "write tests first, one per spec line" and "verification script blocks test editing" are directly applicable to Ingenious's development process (not product features).

### What this means for Ingenious

Draft a chore issue to formalize Spec-Driven Development as an explicit development practice in `docs/process/` (e.g., `spec-driven-development.md`), documenting the 4-step loop (spec → tests → plan review → verify script) and linking to the course as a reference implementation. This would make the methodology discoverable for new contributors and reinforce Principles II and III in practice.

---

## 2026-12-06 — Top 10 GitHub repos for Claude Code (skills, MCP servers, libraries)

**Source:** https://www.linkedin.com/in/rodrigoschmidt/
**Category:** 2. Build process improvement

### Summary

A curated list of the 10 most-starred GitHub repositories built for Claude Code, covering agent skills (SKILL.md files), MCP servers, and libraries. Categorised as addressing: web browser native-input use, repetitive SaaS template UI, robotic press-release copy, and legacy codebase orientation. The common pattern noted: the best repositories don't make the model smarter but more opinionated — encoding taste, restraint, and context (a style guide, a PR checklist, a "how we do things here" doc). Most work with Codex, Cursor, and Copilot as well as Claude Code. Skills already captured in this log: Archify, skill-distill, landing-page-design, Apple Design Skill, quantum-safe.

### Analysis

The "encode taste, restraint, context" framing directly maps to Ingenious's principle-driven approach (AGENTS.md, Principle VIII "Simplicity first", the `web-design-guidelines` skill). The curated list validates Ingenious's existing skill portfolio (skill-creator, web-design-guidelines, change-review, verify-before-done) and suggests appetite for more opinionated, purpose-built skills. The agent-agnostic observation (most skills work with any agent) reinforces Ingenious's Principle VI. The pattern — small SKILL.md files that encode project conventions — is worth reinforcing in `skill-creator` onboarding documentation.

### What this means for Ingenious

Log only. Use as validation that the SKILL.md / agent-skill pattern has strong ecosystem uptake. Consider referencing the "encode taste, not intelligence" framing when writing `skill-creator` or `AGENTS.md` guidance for contributors adding new project skills.

---

## 2026-12-06 — Claude Code harness patterns: hooks, skills, memory, MCP, scheduled jobs

**Source:** https://charliehills.ai/aios
**Category:** 2. Build process improvement

### Summary

An independent practitioner published their 18-part Claude Code harness composition: (1) Hooks — 100+ pre-execution checks Claude cannot skip; (2) Skills — 279 playbooks; (3) Rules file — read before anything; (4) Memory — 2,600+ notes to reduce corrections; (5) Exa — real web page reading; (6) Slack — team pickup; (7) Notion — ideas and calendar; (8) Claude in Chrome — browser automation; (9) Codex — work verification before shipping; (10) GitHub — backup; (11) Claude HUD — memory fullness visibility; (12) cmux — parallel sessions; (13) Mac mini — always-on headless agent; (14) External drive — agent-produced artefact storage; (15) Scheduled jobs — 28 automated tasks; (16) Hermes — Slack idea scoring; (17) Grok Bot — reminders; (18) AI OS for LinkedIn — content planning.

### Analysis

Ingenious's PRD §6.2 describes the web UI as the control surface for an agent harness: session view, workspace panel, trajectory view, git view, stats view, terminal. The 18-part composition above is a practitioner's real-world harness built on top of Claude Code. Key alignment: Ingenious already ships Hooks (`.claude/hooks/`), Skills (`.agents/skills/`), Memory (auto-memory system), and GitHub integration. Key gaps the harness highlights: parallel session management (`cmux` = PRD §6.1 P1 "Subagents"), scheduled/background jobs (PRD §6.1 P1 "Long-running tasks"), and memory-fullness visibility (PRD §6.2 stats view). The 2,600+ memory notes and 100+ hooks figures indicate scale Ingenious's current tooling should handle without hitting size limits.

### What this means for Ingenious

Log and use as a practitioner reference for Ingenious's session/workspace UX design (PRD §6.2). The 18-part composition validates the breadth of PRD features and highlights parallel session management and scheduled tasks as features with proven practitioner demand. No new issue implied — these map to existing PRD items.

---

## 2026-12-06 — Garry Tan (YC CEO) Claude Code workflow: structured review before build

**Source:** https://github.com/garry-tan/gstack
**Category:** 2. Build process improvement

### Summary

Y Combinator CEO Garry Tan ships 4,000+ line features, fully tested, in about an hour using a structured Claude Code prompt that enforces a review-before-code workflow. The prompt makes Claude: (1) decide if the plan is overbuilt, underbuilt, or "engineered enough" before writing any code; (2) run a structured four-layer review — architecture, then code quality, then tests, then performance; (3) review test coverage, edge cases, and failure modes; (4) look for performance risks, scaling issues, and refactoring opportunities; (5) lay out tradeoffs with a clear recommendation; (6) stop and wait for feedback before proceeding. The prompt is in Garry Tan's public `gstack` repo.

### Analysis

This signal validates Ingenious's Principle II ("Spec before code") and Principle III ("Evidence over claims") — the same review-before-code discipline that Ingenious's `pdd`, `plan-analysis`, and `change-review` skills enforce. The structured four-layer review (architecture → code quality → tests → performance) maps closely to what `change-review` request mode does. The "engineered enough" check is analogous to `plan-analysis`'s scope and principles checks. No new issue implied — the pattern is already implemented in Ingenious's existing skills.

### What this means for Ingenious

Log and use as practitioner evidence for Ingenious's review-before-code skills (`pdd`, `plan-analysis`, `change-review`). The "engineered enough" framing and four-layer review structure are worth extracting as explicit criteria in `plan-analysis`'s review checklist.

---

## 2026-12-06 — Harness²: Google Research meta-harness for self-improving agent systems (26k stars)

**Source:** https://github.com/google-research/harness2
**Category:** 2. Build process improvement

### Summary

Google Research built Harness² to tune the system around an AI agent — prompts, tools, memory, skills, and instructions for when to call a subagent — with model weights held fixed. It operates on two levels: (1) proposes a few edits to the harness, runs each version on the same task, and combines changes that helped (without needing the correct answer); (2) keeps the improved harness and takes notes on what worked to guide what it tries on the next task. One round improved scores by up to 11.5 points on WorkBuddy-Bench. 26k stars at time of post. Apache 2.0 license assumed (Google Research standard).

### Analysis

Harness² is a direct signal for Ingenious's own harness engineering: Ingenious's `.claude/hooks/`, `.agents/skills/`, and `docs/process/` files together form a harness that is manually tuned. Harness² demonstrates that the system around a model can be optimised automatically by running tasks with harness variants and combining improvements. This is relevant to Ingenious's planned agent module (PRD §8) and the retrospective/process-improvement loop (`retrospective` skill, `docs/retrospectives/`). The WorkBuddy-Bench benchmark methodology could inform Ingenious's own agent evaluation strategy (PRD §6.1 P2).

### What this means for Ingenious

Log as a research signal for Ingenious's harness engineering and agent module design. When Ingenious's agent loop (PRD §8) is implemented, evaluate whether a Harness²-style variant evaluation loop could automate skill and hook improvement.

---

## 2026-12-06 — Claude Code auto-compact tip: set window to 400k tokens for better long-task recall

**Source:** https://www.linkedin.com/in/nateherk/
**Category:** 2. Build process improvement

### Summary

Setting Claude Code's auto-compact window to 400k tokens (down from the default ~967k) gives noticeably better results on long tasks by compacting before "context rot" degrades recall. Anthropic's context engineering guide acknowledges that recall degrades as the context window fills. The tradeoff is more compactions per session but better per-turn quality. Configuration: `/autocompact` command in Claude Code or `"autoCompactWindow": 400000` in settings.json. The 400k window is also easier on usage limits since each turn does not re-read a nearly full context window.

### Analysis

This signal is directly applicable to Ingenious's development sessions. Ingenious's `.claude/settings.json` does not currently set `autoCompactWindow`. Long agent sessions (auto-ship running an epic, pdd deep research, verify-before-done on a large diff) are exactly the use case where context rot matters. Anthropic's own guide validates this.

### What this means for Ingenious

Add `"autoCompactWindow": 400000` to Ingenious's `.claude/settings.json` via the `update-config` skill, or note it in `docs/process/agent-permissions.md` as a recommended session setting for long tasks.

---

## 2026-12-06 — Integration tests over unit tests: 300% more issues found, same dev speed

**Source:** https://www.linkedin.com/in/antonmartyniuk/
**Category:** 2. Build process improvement

### Summary

Anton Martyniuk (Microsoft MVP, .NET Architect) replaced unit tests with integration tests across a team and measured: 300% more issues found by tests, 50-60% fewer issues found by QA, 3× fewer CI/CD builds, 4-5× faster library/framework updates, same development speed. Root cause: unit tests with mocked repositories never catch real SQL query failures, missing DI registrations, dropped mapping fields, or library update crashes. An integration test runs the real application via HTTP through middleware and handlers against a real database (WebApplicationFactory + Testcontainers + Respawn + Verify snapshot tests). 4,000+ integration tests run in under 8 minutes on a free GitHub Actions runner. Unit tests are still used for domain logic, algorithms/helpers, validators with many edge cases, and architecture tests.

### Analysis

Ingenious's Rust server (PRD §8) has `api-types`, `db`, `services`, `agent`, `git`, `utils` crates. The pattern described here — real HTTP requests through middleware and handler to a real database — applies to Ingenious's Rust server, where integration tests over the API crate hitting a real PostgreSQL/SQLite (`db` crate) would catch SQL, DI, and serialization failures that unit tests cannot. Testcontainers is available for Rust. The "AI agents write the rest in the same style once you have one good test template" observation aligns with Ingenious's `auto-ship` and `code-assist` skills. No existing Ingenious issue addresses the integration-vs-unit test strategy for the Rust server.

### What this means for Ingenious

Log as a process reference for Ingenious's server testing strategy. When implementing the Rust server crates (PRD §8 `db`, `services`), prefer HTTP-level integration tests over mocked unit tests, using Testcontainers for the database. Draft a chore issue to add an integration testing template to `server/` as the first test file for each service crate.

---

## 2026-12-06 — New model drop codebase cleanup prompt (delete → simplify → optimise → automate)

**Source:** https://www.linkedin.com/in/charlywargnier/
**Category:** 2. Build process improvement

### Summary

Charly Wargnier published a reusable prompt for use whenever a new model drops. The prompt asks Claude Code or Codex to: read the entire project; find everything broken, inconsistent, inefficient, or no longer needed; prefer deleting over simplifying, simplifying over optimising, and optimising over automating; run the app, open every page in Chrome and screenshot it; list the 5 biggest hierarchy and density problems first; fix what it's sure about and list the rest for review. The intent is to use each model upgrade as a forcing function for codebase hygiene.

### Analysis

The preference order (delete → simplify → optimise → automate) maps directly to Ingenious's Principle VIII ("Simplicity first") and the instruction style (whole-project read, screenshot-based visual check) is consistent with Ingenious's `verify-before-done` evidence requirement. The model upgrade forcing function pattern could be formalised as a periodic chore task triggered by new model releases.

### What this means for Ingenious

Add this prompt to Ingenious's development process reference (`docs/process/`) as a "new model drop checklist". The delete-first preference order is worth documenting as an explicit guideline for agents working on the codebase.

---

## 2026-12-06 — Yangshun Tay: frontend library recommendations for 2026 (React, Tailwind, shadcn, Oxlint, Vitest)

**Source:** https://www.linkedin.com/in/yangshun/
**Category:** 2. Build process improvement

### Summary

Yangshun Tay (ex-Meta Staff Engineer, Docusaurus creator) published opinionated 2026 frontend library recommendations across 12 categories: UI library → React (largest ecosystem, agents know it best); Headless components → Radix UI / Base UI; Styling → Tailwind (de facto for agents); UI components → shadcn or roll your own; Data fetching → fate (co-locate data like Relay, without GraphQL); State management → Redux for large-scale; Form validation → React Hook Form; Metaframeworks → Void/Next.js/React Router/TanStack Start; Testing → Vitest + Storybook; Bundlers → Vite; Linting → Oxlint (Rust-based, 50-100x faster than ESLint, supports most ESLint rules out of the box); Formatting → Oxfmt (Prettier-compatible, faster); Monorepo → Vite Plus (bundles Vite, Vitest, Oxlint, Oxfmt with a cached task runner).

### Analysis

Ingenious's `apps/web/` currently uses React, TypeScript, Tailwind, shadcn UI conventions, and Biome for lint/format (ADRs 0002, 0010, 0013). The post's recommendations align closely with Ingenious's existing stack: React ✓, Tailwind ✓, shadcn ✓, Vitest ✓, Vite ✓. Key divergence: Ingenious uses Biome (combined linter + formatter); the post recommends Oxlint + Oxfmt as the new Rust-based alternative. Biome and Oxlint/Oxfmt are competing tools; Oxlint is newer and Rust-based but covers fewer rules. Ingenious's ADR 0002 chose Biome for unified lint/format; this post suggests Oxlint + Oxfmt is now the stronger split-tool option. The shadcn / headless + Tailwind + React combination matches exactly Ingenious's approach (ADR 0010). The "AI agents know React best, so you get the best results when generating code" observation reinforces Ingenious's React choice.

### What this means for Ingenious

Log as stack validation for Ingenious's web SPA. The React + Tailwind + shadcn + Vitest + Vite core is fully confirmed. Flag Oxlint/Oxfmt as a future alternative to Biome worth revisiting when Biome coverage stabilises further — worth noting in `docs/decisions/` if Biome is ever reconsidered.

---
