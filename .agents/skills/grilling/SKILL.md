---
name: grilling
description: Use when a story, plan, design, spec or decision should be stress-tested before it is built or recorded, or when the maintainer says "grill me", "grill this plan", "poke holes in this", "interview me about this", "what am I missing", or "are we ready to build this". Also use when a story's acceptance criteria are vague or a pdd design has open questions.
license: MIT
---

# Grilling

A structured interview that turns a fuzzy plan into settled decisions
before anyone builds on it. Every unanswered question in a story becomes a
guess during the build; a guess caught here costs one message, a guess
caught in review costs a rewrite (Principle II).

The decisions are the maintainer's. The facts are yours: never ask the
maintainer something the repository, the PRD, an ADR or a command can
answer.

## When not to use it

- Open-ended idea generation with no plan yet: use `adhd`.
- A plan whose documents already exist and need a consistency check: use
  `plan-analysis`.
- A single factual question: answer it.
- The maintainer asked for an answer, not an interview.

## Workflow

### 1. Map the decision tree

Read what exists first: the issue, `docs/PRD.md` sections it traces to,
related ADRs in `docs/decisions/`, any `output/planning/` design. List the
decisions the plan needs, and for each, which other decisions it depends
on. The **frontier** is every decision whose prerequisites are settled.

### 2. Ask the frontier in rounds

Ask every frontier question in one message, numbered, each with your
recommended answer, worded so "yes" accepts the recommendation:

```markdown
**Q1 — <title>.** <question, with the options when there are several>

Recommended: <your answer and the one-line reason>

---

**Q2 — <title>.** …
```

A question that depends on another question still open this round waits
for a later round. Then stop and wait for the answers.

### 3. Look up facts yourself

When a question needs a fact (does this endpoint exist, which crate owns
this, what does ADR 0006 say), find it before asking: read the file, run
the command, or, if your agent can start subagents, send one with a fresh
context to look. Bring the fact into the question instead of asking for it.

### 4. Recompute and repeat

Each answer settles a branch and opens new questions. Recompute the
frontier and ask the next round. Stop when the frontier is empty: every
branch visited, nothing silently assumed.

### 5. Confirm and hand off

Summarise the settled decisions as a numbered list and ask the maintainer
to confirm it is a shared understanding. Do not act on it before they
confirm. Then route it:

- story details and acceptance criteria → offer to update the issue (show
  the text first; posting needs the maintainer's yes);
- a design → `agent-sop` `pdd`;
- a significant, hard-to-reverse choice → `decision-records`;
- a scope change → `docs/PRD.md` first (Principle I).

## Outputs

- The decision list, in the conversation, and optionally in
  `output/planning/<project>/decisions.md` (Git-ignored).

## Red flags

- Asking the maintainer for a fact a file or command could answer.
- One question per message, dragging the interview out; or questions that
  depend on unanswered ones in the same round.
- A question with no recommended answer.
- Starting to build or writing the spec before the maintainer confirms.

## Provenance

Adapted from `grilling` in https://github.com/mattpocock/skills, path
`skills/productivity/grilling/`, commit
`f72828b1963140a33111a18bb3c4c64ebac305bc`, MIT License, Copyright (c) 2026
Matt Pocock. See `LICENSE`. Ingenious kept the design tree, frontier rounds
with recommended answers and the facts-are-yours rule. It added reading the
PRD and ADRs first, the hand-off to `pdd`, `decision-records` and the PRD,
and a no-subagent fallback, and dropped the emoji question markers.
