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
