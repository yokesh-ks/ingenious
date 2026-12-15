---
name: deep-research
description: "Use when you need to research a topic, technology, tool, AI development, architecture decision, competitor or product opportunity. Triggers: research X, investigate X, what is X, compare X and Y, how does X work, is X production-ready, what are the alternatives to X, deep dive into X, analyse X for Ingenious, find out about X, evaluate X. Use for any question where current evidence, source comparison or multi-dimension synthesis matters."
license: MIT
compatibility: Requires the GitHub CLI (gh).
metadata:
  context: fork
---

# Deep research

Conducts structured, evidence-backed research on technologies, AI developments,
products, frameworks, architecture decisions, competitors and product or process
opportunities. Scales effort to the question — a simple fact check needs one
authoritative source; a broad architectural decision needs independent validation
and trade-off analysis.

## When not to use it

- Logging an external signal (a post, article, announcement) — use `signal-intake`.
- Writing an architecture decision record — use `decision-records`.
- Planning roadmap epics or stories — use `roadmap-planning`.
- Creating a GitHub issue without research backing — use `issue-create`.
- Doing a code review — use `change-review`.

## Research modes

Auto-select based on complexity and uncertainty. The user may override.

| Mode | When to select | Depth |
|---|---|---|
| Quick | Single well-defined fact, version check, brief comparison | 1–2 sources; one search iteration |
| Comparative | Evaluating 2–4 options with known dimensions | 3–6 sources per option; structured table |
| Technical | Understanding how something works; feasibility check | Docs, implementation, known issues |
| Deep | Broad or disputed topics; architectural decisions; unknown-unknowns | Multiple source types, iterative |
| Competitive | Competitor analysis; market positioning | Product docs, public roadmaps, community signals |
| Opportunity | Identifying product, process or infra improvements | PRD gap analysis, feasibility, effort estimate |
| AI technology | New models, agent capabilities, APIs, research breakthroughs | Primary source + adoption evidence |

**Auto-selection rule:** if the question has bounded scope and an authoritative
primary source exists, start with Quick and escalate only when gaps appear. If the
question is "should we adopt X" or "what are the alternatives", start with Deep.

## Workflow

### Phase 1 — Understand the objective

Identify: the research question, the business or technical objective, scope and
constraints, stated assumptions, and the expected deliverable (fact, comparison
table, recommendation, full report). Stop and ask if the question is ambiguous.

### Phase 2 — Broad exploration

Run parallel searches across dimensions: what it is, who uses it, how it compares
to alternatives, known problems, adoption state. Build a research plan listing the
gaps that need deeper investigation.

Never summarise search snippets alone. Fetch the primary pages.

### Phase 3 — Deep investigation

For each identified gap:
- Read official documentation and changelogs.
- Read the GitHub repository: README, issues, recent commits.
- Read technical articles, case studies and research papers.
- Seek independent sources that do not cite each other.
- Note implementation examples and production adoption evidence.

### Phase 4 — Validate evidence

For each important claim:
- Confirm the publication date and software version it applies to.
- Check whether a newer source contradicts it.
- Find at least one independent source for load-bearing facts.
- Label each finding: **[verified]**, **[plausible]** (single source, no
  contradiction) or **[unverified]** (assumption, prediction, or fetch failed).

Never present an unverified finding as a confirmed fact.

### Phase 5 — Analyse and compare

Build a comparison across: technical fit, integration requirements, security,
scalability, maintenance burden, licence, and implementation complexity. Use
evidence from phases 3–4; do not estimate where evidence is absent.

### Phase 6 — Identify opportunities

For each finding, ask whether it maps to a gap in `docs/PRD.md`, an improvement
to `docs/process/`, a new project skill, an existing issue, or an infrastructure
change. Record the mapping, not the action — action happens in phase 8.

### Phase 7 — Recommendations

State, for each option or finding:
- What was discovered and why it is relevant.
- What evidence supports it and what contradicts it.
- What to adopt, what to avoid, and why.
- Implementation requirements, risks and dependencies.

Scale to the mode: Quick produces a cited paragraph; Deep and others follow the
full structure in `references/report-template.md`, saved to
`output/planning/<topic>/research.md`.

### Phase 8 — Actionable handoff

For each identified opportunity, determine the right downstream skill and
prepare the handoff payload. Present it to the maintainer with a yes/no prompt.
**Do not act without approval (Principle IV).**

| Opportunity type | Handoff skill | What to prepare |
|---|---|---|
| External AI signal | `signal-intake` | Pasted content + resolved source URL |
| Product / feature gap | `issue-create` | Story or chore body with research refs |
| Architecture decision | `decision-records` | ADR stub with context, options and trade-offs |
| Process improvement | `issue-create` | Chore body linking the `docs/process/` file |
| New agent skill | `skill-creator` | Skill name, purpose, upstream reference if any |
| Roadmap / strategic | `roadmap-planning` | Signal summary + affected PRD section |

If multiple handoffs are identified, present them in priority order and handle
one at a time.

## Quality standards

- Fetch primary pages; never rely on search snippets alone.
- Label every load-bearing claim: **[verified]**, **[plausible]** or
  **[unverified]**.
- Check information currency: note the version and date each finding applies to.
- Include contradictory evidence; do not present a consensus that does not exist.
- Do not fabricate benchmarks, statistics or implementation details.
- Cite sources close to the claims they support, not only in a distant list.
- Stop iterating when claims have sufficient support; state remaining gaps openly.

## Outputs

- **Inline answer** (Quick): a cited paragraph.
- **Comparison table** (Comparative): structured table + brief recommendation.
- **Research report** (Technical, Deep, Competitive, Opportunity, AI): structured
  document following `references/report-template.md`, saved to
  `output/planning/<topic>/research.md`.
- **Handoff payload** (all modes where opportunities are found): drafted input
  for the downstream skill, presented for approval before execution.

## Agent portability

This skill uses web search and web fetch heavily. If your agent lacks these:
- Use `gh` and `curl` for GitHub content and APIs.
- Ask the user to paste documentation pages into the conversation.
- Note in the report which sources could not be fetched and why.

The workflow phases and quality standards apply regardless of tooling.

## Gotchas

- **Never present search snippets as evidence.** Fetch the primary page; snippets are summaries written by search engines, not the source.
- **Date rot.** A claim that was accurate six months ago may be wrong now. Always check the publication date and version. If the page has no date, label the finding `[plausible]` at best.
- **Single-source trap.** One blog post does not make a consensus. Load-bearing facts need at least two independent sources before being labelled `[verified]`.
- **Handoff before action.** This skill produces a report and a handoff payload. It does not create issues, write ADRs or update the roadmap. Present the handoff and wait for maintainer approval (Principle IV).
- **Scope creep.** A "quick" research question that opens into unknown-unknowns should escalate to Deep mode, not be answered with Quick depth. State the escalation explicitly.

## Provenance

Adapted from the `deep-research` skill in
https://github.com/bytedance/deer-flow, path `skills/public/deep-research/`,
commit `4d0ed05a5daa3ffccc2e5344abb5191c3709fe78`, MIT License,
Copyright (c) 2025 Bytedance Ltd. and/or its affiliates;
Copyright (c) 2025–2026 DeerFlow Authors. See `LICENSE`.
Ingenious kept the tiered-effort principle, iterative research cycle, evidence
validation labelling and quality bar; added research modes with auto-selection,
the 8-phase workflow, Ingenious-specific integration handoffs (signal-intake,
issue-create, decision-records, roadmap-planning, skill-creator) and the agent
portability section; dropped DeerFlow's browser escalation tiers and
slide/video pre-research use cases.
