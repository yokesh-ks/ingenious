# Signal log — Agent skill opportunity

External signals classified as "Agent skill opportunity" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-06 — Archify: interactive diagram skill for coding agents

**Source:** https://github.com/tt-a1i/archify
**Category:** 3. Agent skill opportunity

### Summary

Archify is an open-source agent skill (Apache 2.0, 104k stars) that turns any idea, plan, or codebase into interactive diagrams. It works with Claude Code, Codex, Cursor, OpenCode, and GitHub Copilot. The skill provides 10 diagram types (architecture, sequence, flowchart, etc.), Architecture Diagnosis (dependency cycles, coupling hotspots, layer-rule breaks with fix tasks), one-page explainer answers with conclusion-first structure, story video export (1080p/60fps WebM/MP4), and PR/MR walkthroughs that mark changes directly on diagrams. Output is a self-contained HTML file with light/dark themes, PNG/WebP/JPG export, and route/reach share cards. The skill installs via `npx skills add https://archify.si --skill archify --skill archify-pr` and includes a companion `archify-pr` skill that offers diagrams only for material diffs during PR preparation.

### Analysis

Ingenious's skill system (`.agents/skills/`) and `skill-creator` skill manage adding, adapting, and vendoring project skills. Archify is a mature, widely-adopted agent skill that provides architecture visualization and code analysis capabilities directly relevant to Ingenious's PRD §6.2 (session view, workspace panel) and §8 (agent module). The Architecture Diagnosis feature maps to Ingenious's planned code analysis needs, and the PR walkthrough capability aligns with PRD §6.1 P1 "Code review command (/review)". No existing Ingenious skill provides diagram generation, architecture visualization, or code analysis. Archify's Apache 2.0 license is compatible with Ingenious's Apache 2.0 license (Principle V). The skill-distill signal (logged separately) could potentially be used to distill Archify's capabilities into Ingenious-specific skills.

### What this means for Ingenious

Evaluate whether to vendor Archify as a new project skill under `.agents/skills/archify/` to provide architecture diagramming, code analysis, and PR walkthrough capabilities for Ingenious development. If adopted, it would work with Ingenious's existing `skill-creator` (which handles registration, symlinks, NOTICE, and AGENTS.md updates) and could be used for visualizing Ingenious's own architecture, diagnosing code coupling, and enhancing PR reviews. Run `skill-creator` pre-flight to check compliance before adding. Also consider whether Archify's Architecture Diagnosis could inform Ingenious's own code analysis features (PRD §8 agent module).

---

## 2026-12-06 — skill-distill: automated skill creation from coding sessions

**Source:** https://github.com/sybil-solutions/skill-distill
**Category:** 3. Agent skill opportunity

### Summary

skill-distill is a skill for Claude Code or Codex (the "teacher") that automates distilling a successful coding session into a reusable skill for an open-weight model (the "student" — e.g., omp with DeepSeek-V4.1-Flash). The teacher loops: (1) reads the session and writes a skill for the student, (2) runs the student in tmux on a fresh copy of the starting state with the original prompt and the skill, (3) compares student output to the reference, (4) finds the first failure and fixes the skill, (5) repeats three trials per version until the student matches the reference. The maintainer makes the final acceptance decision by comparing results side by side. The repo includes adapters for omp, Codex, Claude Code, pi, and opencode; requires tmux, git, Python 3.10+, and the student harness. MIT licensed, 1.3k stars.

### Analysis

Ingenious's skill system (`.agents/skills/`) and `skill-creator` skill manage adding, adapting, and vendoring project skills. skill-distill provides a systematic way to *produce* skills from successful sessions — a capability Ingenious does not yet have. The teacher/student loop with three-trial verification aligns with Ingenious's evidence-over-claims principle (Principle III). No existing Ingenious skill or issue addresses automated skill distillation from sessions. The skill-distill skill itself could be vendored as a project skill (MIT license compatible with Apache 2.0 via NOTICE), and its produced skills could populate `.agents/skills/` for tasks Ingenious repeats often.

### What this means for Ingenious

Evaluate whether to vendor skill-distill as a new project skill under `.agents/skills/skill-distill/` to enable systematic skill creation from successful Ingenious sessions. If adopted, it would work with Ingenious's existing `skill-creator` (which handles registration, symlinks, NOTICE, and AGENTS.md updates) and could produce skills for repetitive tasks like PRD-to-code workflows, common refactorings, or test generation. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-05 — Elaya Design landing-page-design skill

**Source:** https://github.com/elayadesign/ai-design-skills/tree/main/skills/landing-page-design
**Category:** 3. Agent skill opportunity

### Summary

Elaya Design open-sourced a `landing-page-design` skill that provides a complete system for building high-converting landing pages. The skill has two halves: Part A covers strategy and structure (intake questions, page structure with required above-the-fold elements, mid-page argument sections, bottom objection handling, layout selection across four types, conversion rules, copywriting formulas, build order, and SEO/AEO guidance). Part B is a non-negotiable visual system with strict typography rules (Geist/Manrope/Poppins only, no Inter/Roboto, no italics, no ultra-bold, type scale locked to Tailwind steps, named text styles), spacing, corner radius, backgrounds, hero layout, icons, and motion tokens. The skill is designed to be consulted for ANY landing page, marketing site, web UI, page section, component, or prototype. The LinkedIn post demonstrates using Wispr Flow voice input to answer the skill's intake questions conversationally.

### Analysis

Ingenious has a `web-design-guidelines` skill that reviews `apps/web/src/` against Vercel Web Interface Guidelines and Ingenious stack conventions (Tailwind, Shadcn UI, Biome, feature structure, ADRs 0002/0009/0010/0013). The `landing-page-design` skill is more comprehensive — it covers strategy, copywriting, conversion psychology, and a complete visual token system, not just code review guidelines. No existing Ingenious skill provides the intake-to-design pipeline or the strict visual token system this skill defines. The skill is MIT licensed (per the repo's LICENSE file) and would need its license preserved if adapted/vendored.

### What this means for Ingenious

Evaluate whether to vendor or adapt the `landing-page-design` skill as a new project skill under `.agents/skills/` to provide a complete design system for Ingenious's web UI work (landing pages, marketing components, dashboard prototypes). If adopted, it would complement the existing `web-design-guidelines` skill by adding the strategic/intake layer and the strict visual token system. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-06 — quantum-safe: post-quantum cryptography migration skill

**Source:** https://github.com/DrCintas/quantum-safe
**Category:** 3. Agent skill opportunity

### Summary

quantum-safe is an open-source MIT-licensed agent skill for Claude Code and any agent that supports Agent Skills. It migrates a codebase to post-quantum cryptography in five steps: (1) Inventory — a bundled scanner finds RSA, ECDH/X25519, ECDSA/EdDSA, legacy ciphers, and TLS settings that block post-quantum key exchange; (2) Prioritize by how long the data must stay secret ("harvest now, decrypt later" cases first); (3) Migrate key exchange to hybrid ML-KEM (X25519MLKEM768) and signatures to ML-DSA / SLH-DSA behind one crypto-agile module; (4) Verify with tests after every change, including backward-compatibility and live TLS handshake checks; (5) Report — writes a `QUANTUM_SAFE.md` and adds rules so future changes stay quantum-safe. Installed via `/plugin marketplace add DrCintas/quantum-safe` and `/plugin install quantum-safe@quantum-safe`. Not a certification or audit; intended as a migration assistant only.

### Analysis

Ingenious's server crate (`server/`) uses Rust with TLS handling for the WebSocket/HTTP layer (PRD §8). The quantum-safe skill is relevant to Ingenious's production deployment security posture and to Ingenious's own agent skill system (`.agents/skills/`). No existing Ingenious skill or issue addresses post-quantum cryptography migration. The MIT license is compatible with Ingenious's Apache 2.0 license (Principle V) with NOTICE entry. The five-step inventory-migrate-verify-report pattern aligns with Principle III (evidence over claims) and could be adapted into a Rust-specific variant for `server/`. The skill-creator workflow handles installation.

### What this means for Ingenious

Evaluate whether to vendor quantum-safe as a project skill under `.agents/skills/quantum-safe/` to provide post-quantum migration capability for Ingenious's own TLS configuration and crypto usage in `server/`. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-06 — Apple Design Skill: Apple HIG as an agent skill

**Source:** https://github.com/dickwu/apple-design-skill
**Category:** 3. Agent skill opportunity

### Summary

Apple Design Skill is an open-source agent skill that packages Apple's 123-page Human Interface Guidelines into a form coding agents can consult. It covers UI/UX review, typography, layouts, spacing, Apple accessibility principles, Liquid Glass, dark mode, and avoiding generic AI-generated designs. Compatible with Claude Code, Codex, Cursor and other AI coding agents.

### Analysis

Ingenious's `web-design-guidelines` skill reviews `apps/web/src/` files against Vercel Web Interface Guidelines and Ingenious stack conventions (Tailwind, Shadcn UI, Biome, ADRs 0002/0009/0010/0013). The Apple Design Skill is complementary: it encodes platform-specific interaction and accessibility guidelines rather than Tailwind/Shadcn conventions. Ingenious's web UI (PRD §6.2) could benefit from Apple-style spacing, typography, and accessibility review. No existing Ingenious skill covers Apple HIG review or Liquid Glass / dark mode guidelines. License compatibility must be verified before vendoring (Principle V).

### What this means for Ingenious

Review the license and evaluate whether to vendor or adapt Apple Design Skill as a supplement to `web-design-guidelines` for UI/UX reviews in `apps/web/`. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-06 — Claude-BugHunter: 85 bug-hunting skills from 681 vulnerability reports (28k stars, MIT)

**Source:** https://github.com/claude-bug-hunter/claude-bug-hunter
**Category:** 3. Agent skill opportunity

### Summary

Claude-BugHunter gives coding agents 85 bug-hunting skills drawn from 681 published vulnerability reports, targeting five agent harnesses including Claude Code and Codex. Teams point it at their staging app for a prioritised fix list. In Claude Code, plain Python maps endpoints and checks which hosts are allowed at no token cost; the model handles judgment calls. 28k stars, MIT code, CC BY 4.0 skills.

### Analysis

Ingenious's PRD §7 covers the sandbox and security model for agent execution, and §6.1 P1 includes a planned code review command. Claude-BugHunter is an agent-skill-based security scanner directly applicable to Ingenious's own codebase and to the agent security features planned in PRD §7. The dual-license approach (MIT code, CC BY 4.0 skills) requires checking CC BY 4.0 compatibility with Ingenious's Apache 2.0 license (Principle V) before vendoring. The plain-Python endpoint mapping at no token cost aligns with Ingenious's cost-efficiency goals (PRD §6.1 P2).

### What this means for Ingenious

Evaluate whether to vendor Claude-BugHunter as a project skill for security scanning Ingenious's own server and web UI before releases. Confirm license compatibility. Run `skill-creator` pre-flight to check compliance before adding.

---

## 2026-12-06 — Cloudflare Security Audit Skill and 12-repo security toolkit for AI-built apps

**Source:** https://github.com/cloudflare/security-audit-skill
**Category:** 3. Agent skill opportunity

### Summary

Cloudflare open-sourced a Security Audit Skill that makes coding agents audit an entire codebase for security issues (77.5k stars). Yurii Rebryk (YC W24) curated 12 security-focused repos for founders shipping with AI agents: Strix — AI attacker with working exploits (78.2k stars); Cloudflare Security Audit Skill (77.5k); Trivy — vulnerable packages/configs across Docker/K8s/Terraform (39.7k); Nuclei — live app scanning for known vulnerabilities (33.3k); Infisical — open-source secrets management (30.8k); TruffleHog — leaked API keys in git history (29.7k); SkillSpector by NVIDIA — checks agent skills for prompt injections and data leaks (27.6k); Semgrep — insecure code patterns in PRs (17.9k); Codex Security by OpenAI — finds and fixes vulnerabilities (14.4k); Claude Code Security Review by Anthropic — security check per PR (7.1k); PyRIT by Microsoft — LLM app jailbreaks and prompt injections (5.1k); Comp AI — compliance automation open-source Vanta/Drata alternative (2.1k).

### Analysis

Ingenious's PRD §7 covers the sandbox and security model for agent execution. SkillSpector by NVIDIA (27.6k stars) is particularly relevant — it checks agent skills for hidden prompt injections and data leaks, directly applicable to Ingenious's `.agents/skills/` directory. TruffleHog (29.7k) aligns with Ingenious's existing secret-detection pre-commit hook and could add git-history scanning that the hook does not cover. The Cloudflare Security Audit Skill (77.5k) provides codebase-wide security review for Ingenious's own `server/` and `apps/web/`. License compatibility must be checked for each before vendoring (Principle V).

### What this means for Ingenious

Evaluate the Cloudflare Security Audit Skill and SkillSpector as candidates for vendoring via `skill-creator`. SkillSpector is especially relevant — it checks Ingenious's own skill directory for prompt injections and data leaks. Consider adding TruffleHog git-history scanning to CI to complement the existing secret-detection pre-commit hook. Log the full 12-repo list as a security reference for PRD §7.

---

## 2026-12-06 — ashishyd/ashish-claude-skills: dev-loop, quality-gates, feature-flow skills

**Source:** https://github.com/ashishyd/ashish-claude-skills
**Category:** 3. Agent skill opportunity

### Summary

Ashish Yadav (VP/CTO) open-sourced a Claude Code skills collection with three capability groups: (1) Engineering workflow — a dev-loop skill for multi-file tasks, task-brief skill for handing work to smaller models or subagents, standards-review before code is called done, and dependency/circular-import checks; (2) quality-gates plugin — security/login-access rules, personal-data rules (GDPR, CCPA), threat modelling, Vitest and Playwright, design/UX audits; (3) feature-flow plugin — Opus plans each feature, Sonnet builds each step in a fresh subagent, README stays in sync. Additional skills: vibe-coder, pr-review, repo-health. Each skill is a folder with a SKILL.md and a small Python script using only the standard library — no third-party packages.

### Analysis

Ingenious's existing skills cover a similar surface: `agent-sop`, `plan-analysis`, `verify-before-done`, `change-review`, and `pr-creator`. The feature-flow pattern — Opus plans, Sonnet builds in fresh subagents, README stays in sync — directly maps to Ingenious's `auto-ship` skill's story-build pipeline and is a practitioner reference for how to structure multi-model, multi-subagent feature delivery. The quality-gates GDPR/CCPA personal-data rules are relevant to Ingenious's server if it handles user data at scale (PRD §7). The dependency/circular-import check could complement Ingenious's web SPA biome checks.

### What this means for Ingenious

Log and use as a practitioner reference for Ingenious's `auto-ship` and `agent-sop` skills. The feature-flow Opus/Sonnet model routing pattern is worth evaluating when Ingenious reaches multi-model support (PRD §6.1 P1 "Provider adapters"). The quality-gates GDPR rules are worth noting for future server-side user data handling (PRD §7).

---

## 2026-12-06 — 27 engineering-books agent skills (328.5k stars): grill-me, to-spec, to-tickets, tdd, code-review

**Source:** https://github.com/artem-kukharenko/skills
**Category:** 3. Agent skill opportunity

### Summary

A skill collection with 328.5k stars encoding senior-engineer habits from classic engineering books (The Pragmatic Programmer, Domain-Driven Design, A Philosophy of Software Design) into 27 coding-agent skills. Key skills: `/grill-me` (questions the agent about the plan before writing any code); `/to-spec` (turns discussion into a spec in an issue tracker); `/to-tickets` (breaks spec into small tickets with clear dependencies); `/tdd` (writes failing test first, then code to pass); `/code-review` (checks changes against standards and spec); `/improve-codebase-architecture` (suggests where to simplify design); plus 20 more. Each skill is small and works alongside others; works in Claude Code, Codex, Copilot, Gemini CLI and other agents.

### Analysis

Ingenious's existing skill pipeline — `pdd` (spec before code), `code-task-generator` (break spec into tasks), `verify-before-done` (evidence over claims), `change-review` (code review), `plan-analysis` (check plan against principles) — closely mirrors the `/grill-me` → `/to-spec` → `/to-tickets` → `/tdd` → `/code-review` pipeline, validating Ingenious's approach. The `/tdd` skill (failing test first, then implementation) complements Ingenious's `verify-before-done` by ensuring tests precede code. The agent-agnostic design directly aligns with Ingenious's Principle VI. At 328.5k stars this is extraordinary ecosystem uptake. License not confirmed in the post — check before vendoring (Principle V).

### What this means for Ingenious

Log and use as a validation reference for Ingenious's own skill pipeline. The `/grill-me` and `/to-spec` skills are worth reviewing before writing Ingenious's own intake/spec phase additions to `agent-sop`. Evaluate vendoring via `skill-creator` after confirming the license.

---

## 2026-12-06 — review-pr skill: PR review tracing dependencies beyond the diff

**Source:** https://github.com/nowaliraza/skills
**Category:** 3. Agent skill opportunity

### Summary

Ali Raza (Engineering Manager, Payments @ PostEx) published `review-pr`, a Claude Code skill for reviewing pull requests before they go to production. The skill prompts the agent to ask: (1) what was the requirement? (2) how did the code behave before this change? (3) which other parts of the application depend on that behaviour? The key technique is dependency tracing beyond the diff: for example, a PR adding a new payment status should trace the status from the API to the settlement report, even if the PR only changed one of them. Reports bugs with code pointers, reproduction conditions, and suggested fixes. Install via `npx skills add nowaliraza/skills --skill review-pr`.

### Analysis

Ingenious's `change-review` skill dispatches an independent reviewer subagent for code review. The `review-pr` skill's dependency-tracing approach — following changed values through the application to find downstream breakage — is a materially different and complementary technique. This maps to Ingenious's PRD §6.1 P1 "Code review command (/review)" and reinforces the case for deeper dependency tracing in Ingenious's own review skill. The `npx skills add` install mechanism matches Ingenious's planned skill registry approach (PRD §6.2).

### What this means for Ingenious

Log and use as a practitioner reference for Ingenious's planned `/review` command (PRD §6.1 P1). Consider whether the dependency-tracing prompting pattern should be incorporated into the `change-review` skill or offered as an optional deep-review mode.

---

## 2026-12-06 — 28 Claude Code plugins/skills curated list (4.2M aggregate stars)

**Source:** https://www.linkedin.com/in/rajivselvaraj/
**Category:** 3. Agent skill opportunity

### Summary

Rajiv Selvaraj curated 28 Claude Code plugins and skills with 4.2M aggregate stars, organised into five groups: (1) Harness — superpowers (plan/build/test), ECC (skills/memory/security), karpathy-skills (avoid AI coding mistakes), ponytail (write less code), ruflo (agent swarms); (2) Skills — rea (reverse-engineer any app), mattpocock/skills (engineering skills), anthropics/skills (official skills), next.js, agent-skills (production-grade checks), Front-End-Checklist; (3) Design — ui-ux-pro-max (interface guidance), taste-skill (stop generic AI look), impeccable (critique and polish designs), open-design, storybook, hyperframes (HTML to video), ppt-master; (4) Context — caveman (65% fewer tokens), claude-mem (context across sessions), Understand-Anything (maps codebase as a graph), headroom (compress what model reads); (5) Everyday — prompts.chat, RuView, career-ops, Mole (Mac cleanup), humanizer (remove AI tells).

### Analysis

Several entries are directly relevant to Ingenious: `taste-skill` (stop generic AI look) complements `web-design-guidelines`; `impeccable` (critique and polish designs) is a candidate for vendoring alongside `web-design-guidelines` and `landing-page-design`; `Understand-Anything` (maps codebase as a graph) is relevant to Ingenious's planned workspace panel (PRD §6.2); `headroom` (compress what model reads) aligns with the token-cost optimization signal (issue #346 from Spotify Shunt). License must be checked for each before vendoring (Principle V).

### What this means for Ingenious

Priority candidates for `skill-creator` evaluation: `taste-skill`, `impeccable`, `Understand-Anything` (codebase graph — could inform PRD §6.2 workspace panel design), and `headroom` (token compression, related to issue #346). Run `skill-creator` pre-flight on each before adding.

---

## 2026-12-06 — Charlie Hills: 25 skills that give Claude "a whole office" (4 GitHub repos)

**Source:** https://charliehills.ai/aios
**Category:** 3. Agent skill opportunity

### Summary

An independent practitioner published a curated guide of 25 Claude skills from four GitHub repos (Anthropic's official skills, Superpowers, Marketing Skills, Remotion), organised by project phase: (1) Design it — Frontend Design; (2) Package it — DOCX, PPTX and PDF; (3) Market it — Copywriting and SEO Audit; (4) Build it — Skill Creator and Git Worktrees; (5) Verify it — Systematic Debugging, Webapp Testing. Install line per skill; each loads when that job comes up. The post positions skill collections as building a "whole office" around Claude, eliminating repeated re-explanation.

### Analysis

This signal validates Ingenious's existing skill portfolio (`.agents/skills/`) and reinforces the "one skill per job" design principle already embedded in `AGENTS.md`. The five-phase organisation (Design → Package → Market → Build → Verify) maps closely to Ingenious's feature-delivery stages (`docs/feature-delivery.md`). The Marketing and Packaging phases (DOCX, PPTX, Copywriting) are outside Ingenious's current PRD scope but indicate demand for broader skill coverage. The guide's install-line pattern (one command per skill) is consistent with Ingenious's `skill-creator` onboarding flow. The MIT-compatible skills from Superpowers and Remotion could be candidates for future vendoring.

### What this means for Ingenious

Log as validation of the "skill-per-job" and phase-based skill organisation approach. Cross-reference with `docs/feature-delivery.md` to confirm skill coverage at each stage. The Superpowers and Remotion skill patterns are worth reviewing for future `skill-creator` additions.

---
