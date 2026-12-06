# Signal log — Market / ecosystem signal

External signals classified as "Market / ecosystem signal" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-06 — Software Factory (cbeeswax) autonomous dev loop

**Source:** https://github.com/cbeeswax/software-factory
**Category:** 8. Market / ecosystem signal

### Summary

Software Factory (cbeeswax/software-factory) is an open-source "agentic software factory for Claude Code" that automates the entire development cycle: it creates GitHub issues, designs solutions, writes code, reviews, merges, and creates new issues to repeat the cycle continuously with no human intervention. The project has 132 stars, 20 forks, is licensed under The Unlicense, and is actively maintained (last push 2026-12-06). It targets Claude Code specifically and positions itself as a fully autonomous development loop — "GitHub issues in, reviewed pull requests out."

### Analysis

This is a direct competitive signal in the agent workspace/harness space that Ingenious's PRD §1 describes: a web-native coding harness (Agent, web platform and board) launched via `npx ingenious`. Key overlaps: both automate the development cycle using AI agents, both integrate with GitHub Issues/PRs, both aim for continuous autonomous operation. Key differences: Software Factory is Claude Code-specific (Ingenious is agent-agnostic per Principle VI), appears to be a CLI/orchestration tool rather than a web UI (Ingenious PRD §3 non-goals: "A desktop app, terminal UI or editor extension as a delivery surface"), and uses The Unlicense (Ingenious uses Apache 2.0 per Principle V). No Ingenious issue or PRD section addresses competitive positioning — Principle VII forbids naming competitors in product docs.

### What this means for Ingenious

Log only — no issue (Principle VII: market/ecosystem signals must never appear in product docs). Track Software Factory's approach to autonomous issue-to-PR loops as context for Ingenious's own automation roadmap (PRD Phase 0 launcher, Phase 1 agent loop). The "GitHub issues in, reviewed PRs out" framing and continuous 24x7 operation model are worth noting for Ingenious's own positioning and the `auto-ship` skill's epic/story automation, but any such work must not reference Software Factory or cbeeswax in product-facing materials.

---

## 2026-12-06 — OpenBot (CopilotKit) agent workspace major release

**Source:** https://open.bot
**Category:** 8. Market / ecosystem signal

### Summary

OpenBot by CopilotKit launched a major feature release announcing 14,000 GitHub stars and 15 new capabilities: OpenBot Cloud, Generative UI 2.0, Subagents, Settings MCP, Teach a Bot, Bring your AI plans, Skins (Muse, Dots, Duet), Desktop app (Mac Apple Silicon, Mac Intel, Windows), Bot Group Chats, Long running tasks, Routines & Goals, Organizations & Teams, Governance & Permissions, Computer-use, and Share Bots. The product positions itself as "Open Source & Enterprise-Ready Agent Workspace" with the tagline "AI coworkers on your terms" and "Bring your agents. Keep your stack." — a composable workspace for agents, models, and tools with modular design allowing provider switching while keeping existing infrastructure.

### Analysis

This is a direct competitor signal in the agent workspace/harness space that Ingenious's PRD §1 describes: a web-native coding harness launched via `npx`. Key overlaps: both target agent + human collaboration, both emphasize composable/modular agent workspaces, both support MCP tools (PRD §6.1 P1), subagents (PRD §6.1 P1), and desktop deployment. Key differences: OpenBot ships desktop apps (Ingenious PRD §3 non-goals: "A desktop application. Ingenious is web-only"), has 15 announced features including team/organization features (Ingenious G5 "optional hosted team mode" is later), computer-use (PRD §7 sandbox), and skins/themes. OpenBot's "Bring your agents. Keep your stack." positioning mirrors Ingenious's provider adapter approach. No Ingenious issue or PRD section addresses competitive positioning — Principle VII forbids naming competitors in product docs.

### What this means for Ingenious

Log only — no issue (Principle VII: market/ecosystem signals must never appear in product docs). Track OpenBot's feature velocity and adoption as context for Ingenious's roadmap prioritization, especially around P1 MCP tools, P1 subagents, P2 skills/hooks, and the team mode (G5). The "composable workspace" framing and "Bring your agents. Keep your stack." messaging are worth noting for Ingenious's own positioning and documentation strategy, but any such work must not reference OpenBot or CopilotKit in product-facing materials.

---

## 2026-12-06 — Microsoft AI Agents for Beginners course (82k stars)

**Source:** https://github.com/microsoft/ai-agents-for-beginners
**Category:** 8. Market / ecosystem signal

### Summary

Microsoft open-sourced "AI Agents for Beginners", an 18-lesson free course on building AI agents with 82k stars and MIT license. The course covers tool use + agentic RAG, planning & multi-agent systems, MCP, A2A, memory & computer use, production deployment, and prompt injection security. Each lesson includes a written guide, runnable Python code, and most have short videos. Available in 50+ languages. The repository structure has 18 lesson directories (00-course-setup through 18-securing-ai-agents) plus supporting folders for agents, devcontainers, GitHub workflows, VS Code config, images, scripts, tests, and translations.

### Analysis

This is a market/ecosystem signal (category 8) about Microsoft's educational offering in the AI agent space. It directly relates to the topics Ingenious's PRD addresses: agent loops (PRD §6.1), MCP tools (P1), subagents (P1), sandbox/security (PRD §7), and production deployment. The course's MIT license is compatible with Ingenious's Apache 2.0 license (Principle V). The course content validates the relevance of Ingenious's planned features (MCP, multi-agent, sandbox, security) but also represents a free, high-quality educational alternative that could reduce the learning curve for engineers adopting agent-based workflows. No existing Ingenious issue addresses educational content or training materials — Principle VII forbids naming competitors in product docs.

### What this means for Ingenious

Log only — no issue (Principle VII: market/ecosystem signals must never appear in product docs). Track this course's adoption as context for Ingenious's onboarding (PRD §6.2 P1 "Onboarding — A first-run guide") and documentation strategy. The course's lesson structure and runnable examples could inform how Ingenious structures its own getting-started experience, but any such work must not reference Microsoft or this course in product-facing materials.

---

## 2026-12-05 — Awesomic open-sourced internal AI workspace

**Source:** https://github.com/awesomic/awesomic
**Category:** 8. Market / ecosystem signal

### Summary

Awesomic open-sourced their internal AI workspace after 7 years of use by a ~100-person team across 4,000 companies and 50,000 projects. It is an "agents + humans = super intelligence" platform combining chats, projects, files, calls, 1,500+ integrations/skills/AI workflows, with cloud, mobile, and desktop apps. The core is MIT licensed; enterprise features live in `ee/` folders under a separate license. The stack is Bun (backend), React + Vite + Tailwind (frontend), with an AGENTS.md for coding agents and a skill system for installation. Self-hosting uses Docker with a setup script. The product positions itself as "sovereign AI" — any model, no vendor lock-in, private.

### Analysis

Awesomic is a direct competitor in the "agent harness" space that Ingenious's PRD §1 describes: a web-native coding harness with agent + web UI launched via `npx`. Key overlaps: both target agent + human collaboration, both use React/Tailwind stacks, both have skill systems, both offer self-hosting. Differences: Awesomic is a broader "AI workspace" (landing pages, decks, videos, images) not just coding; it ships desktop/mobile apps (Ingenious PRD §3 non-goals: "A desktop application. Ingenious is web-only"); it has 1,500+ integrations vs Ingenious's planned MCP tools (P1); it has a cloud with expert marketplace. Awesomic's MIT core + enterprise split mirrors a common open-core model. No Ingenious issue or PRD section addresses competitive positioning — Principle VII forbids naming competitors in product docs.

### What this means for Ingenious

Log only — no issue (Principle VII: market/ecosystem signals must never appear in product docs). Track Awesomic's adoption and feature velocity as context for Ingenious's roadmap prioritization, especially around P1 MCP tools, P1 subagents, and P2 skills/hooks. The open-core licensing model and skill installation pattern are worth noting for Ingenious's own launcher and skill system design.

---
