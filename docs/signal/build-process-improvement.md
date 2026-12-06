# Signal log — Build process improvement

External signals classified as "Build process improvement" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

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
