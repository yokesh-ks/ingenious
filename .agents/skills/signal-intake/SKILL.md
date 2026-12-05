---
name: signal-intake
description: Use when you have pasted external content — a LinkedIn post, article, announcement, release note, discussion, or any signal that might affect Ingenious's direction, process or build — and want to classify it, record it in the signal log, and optionally trigger a downstream action. Triggers include "process this", "log this signal", "capture this", "intake this article/post/announcement", "what should I do with this?", or any paste of external material with no other instruction.
---

# Signal intake

Classify pasted external content into one of 13 actionable categories,
append a structured entry to `docs/signal/log.md`, and offer downstream
actions appropriate to the category.

Each entry records: date, source URL or description, category, one-paragraph
summary, and a "what this means for Ingenious" field. The log is a durable,
searchable record of signals that informed the project.

## When not to use it

- Creating a GitHub issue from scratch — use `issue-create`.
- Writing a decision record — use `decision-records`.
- Adding a project skill — use `skill-intake`.
- Reviewing a PR or responding to code review — use `change-review`.

## Inputs

| Input | Required | Description |
|---|---|---|
| Pasted content | Yes | The external text to classify and log |
| Source | No | URL or description ("LinkedIn post by X", "HN thread") |
| Date | No | Defaults to today (ISO 8601) |

## Workflow

### 1. Read and understand

Read the pasted content in full. Identify the main claim, development or
event it describes. Note who published it and when if stated.

### 2. Classify

Assign the single best-fit category from the table below. When two
categories apply, pick the one with the more specific downstream action.

**Core — process and product routing**

| # | Category | Signal looks like |
|---|---|---|
| 1 | Product opportunity | A user need, gap or capability that Ingenious does not yet address |
| 2 | Build process improvement | A technique, tool or practice that could improve how Ingenious is built |
| 3 | Agent skill opportunity | An agent workflow, SOP or integration that could become a project skill |
| 4 | Team / agent process | A coordination, handoff, or working-agreement pattern |
| 5 | Strategic / roadmap signal | A market development, competitor move, or funding event affecting direction |

**Ingenious-specific — maps to PRD sections**

| # | Category | PRD anchor |
|---|---|---|
| 6 | Tool / platform update | §6.1 — provider adapters, integrations |
| 7 | Protocol / standard update | §6.1 — MCP, OpenAPI, WebSocket, git |
| 8 | Market / ecosystem signal | Positioning / non-goals (never surfaces in product docs — Principle VII) |
| 9 | Security / sandbox | §7 — OS sandbox on macOS/Linux/Windows |
| 10 | Platform capability | §7 — browser, OS, runtime capabilities |
| 11 | UX / interaction pattern | §6.2 — session view, workspace panel, approvals |
| 12 | Ecosystem / dependency | Stack: Node, Rust, React, Vite, Biome, Tailwind |
| 13 | Regulatory / compliance | §7 — all data on-device, opt-in telemetry |

### 3. Summarise

Write two things:

- **Summary** (2–4 sentences): what the content says, stripped of hype.
- **What this means for Ingenious** (1–3 sentences): the concrete implication
  — what could change, what to watch, or why it is a no-op.

### 4. Append to the log

Ensure `docs/signal/log.md` exists (create with the header below if not).
Prepend a new entry in this format:

```markdown
## <date> — <category name>

**Source:** <URL or description>
**Category:** <number>. <category name>

### Summary

<2–4 sentence summary>

### What this means for Ingenious

<1–3 sentence implication>

---
```

The file header (created once, never repeated):

```markdown
# Signal log

External signals that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---
```

### 5. Offer downstream actions

Present the downstream action for the chosen category. Ask the maintainer
whether to proceed. **Do not act until they say yes.**

| Category | Downstream action to offer |
|---|---|
| 1 Product opportunity | "Create a story stub with `/issue-create`?" |
| 2 Build process improvement | "Create a chore issue with `/issue-create`? Link it to the relevant `docs/process/` file." |
| 3 Agent skill opportunity | "Run the `/skill-intake` pre-flight checklist for a new skill?" |
| 4 Team / agent process | "Link this to `docs/process/working-agreements.md` or an SOP and note it?" |
| 5 Strategic / roadmap signal | "Trigger `/decision-records` or `/roadmap-planning`?" |
| 6 Tool / platform update | "Flag the affected integration or adapter crate in a note?" |
| 7 Protocol / standard update | "Create a chore issue to track the adapter change?" |
| 8 Market / ecosystem signal | Log only — no downstream action (Principle VII). |
| 9 Security / sandbox | "Create a chore or bug issue?" |
| 10 Platform capability | "Create a story or chore stub?" |
| 11 UX / interaction pattern | "Create a product opportunity entry (category 1)?" |
| 12 Ecosystem / dependency | "Flag the affected layer (web / server / tooling) in a note?" |
| 13 Regulatory / compliance | "Create a chore issue or draft an ADR stub?" |

### 6. Report

Output a one-line confirmation:

```
Logged: docs/signal/log.md — <date> — <category name>
```

If a downstream action was accepted, name it and the output it produced.

## Red flags

- About to log a signal without reading the pasted content first.
- About to infer "what this means for Ingenious" from the category name alone
  (not the content).
- About to trigger a downstream action before the maintainer says yes.
- About to log a market/ecosystem signal (category 8) anywhere except
  `docs/signal/log.md` — it must never appear in product docs (Principle VII).
- About to create more than one log entry per invocation.

## Outputs

- `docs/signal/log.md`: one new entry prepended.
- Optionally: a GitHub issue stub, an ADR stub, or a skill pre-flight note —
  only after maintainer approval.
