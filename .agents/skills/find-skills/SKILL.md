---
name: find-skills
description: "Use when you want to discover what skills are available, find a skill for a specific task, or check whether a skill exists before creating one. Triggers: how do I do X, is there a skill for X, find a skill for X, what skills exist, can you do X automatically, do we have something for X, I want to automate X, what can I use for X."
license: MIT
compatibility: Requires the GitHub CLI (gh) and git.

---

# Find skills

Discovers installed project skills and suggests external skills that could be
adapted. Covers what is already available in `.agents/skills/`, what can be
found upstream on GitHub, and how to bring a new skill in via `skill-creator`.

## When not to use it

- Adding or adapting a skill — use `skill-creator`.
- Running a skill you already know the name of — invoke it directly.
- Researching an external tool or technology in depth — use `deep-research`.

## Workflow

### Step 1 — Understand the need

Identify:
- The domain or area (code review, release, planning, research, etc.).
- The specific task the user wants to automate or streamline.
- Whether they want an existing skill or are open to creating one.

### Step 2 — Search installed skills

List `.agents/skills/` and read each skill's `description` frontmatter field.
Match against the domain and task. Present any matches with:
- Skill name and one-line purpose (from `description`).
- Trigger phrases that invoke it.
- Whether it covers the full need or only part of it.

If a match covers the full need, stop here.

### Step 3 — Search for external skills

If no installed skill matches, search GitHub for skills that could be adapted.
Check these upstream sources first:

- https://github.com/bytedance/deer-flow/tree/main/skills/public/
- https://github.com/obra/superpowers
- https://github.com/addyosmani/agent-skills
- https://github.com/github/spec-kit

Search terms by domain:

| Domain | Search terms |
|---|---|
| Code review | "code review skill", "pr review skill" |
| Release / publish | "release skill", "changelog skill", "publish skill" |
| Planning / roadmap | "roadmap skill", "pdd skill", "planning skill" |
| Testing / validation | "test skill", "verify skill", "quality skill" |
| Documentation | "docs skill", "adr skill", "decision records skill" |
| Research | "deep research skill", "investigate skill" |
| Agent process | "sop skill", "workflow skill", "agent sop" |
| Security | "security review skill", "vulnerability skill" |
| Signals / intake | "signal intake skill", "intake skill" |

For each candidate: note the upstream URL, the licence (must be OSI-approved),
and how much adaptation it needs to fit Ingenious conventions. A skill that
changes only paths and cross-references is type (c) vendored; one that changes
more is type (b) adapted — both go through `skill-creator`.

### Step 4 — Present options

For each match (installed or external):

```
Name:    <skill-name>
Source:  installed | <upstream URL>
Purpose: <one-line description>
Use:     <trigger phrase | run skill-creator to adapt>
Fit:     full | partial — <what it does not cover>
Licence: <SPDX> (for external only)
```

### Step 5 — No skill found

If nothing matches:
1. Help with the task directly using normal conversational behaviour.
2. Offer to create a new skill: "Want me to run `/skill-creator` to build one?"

Do not create the skill without the user's confirmation.

## Outputs

- A list of matching installed skills with invoke instructions.
- A list of candidate external skills with upstream URLs, licences and
  adaptation notes.
- A `/skill-creator` trigger prompt if the user wants to proceed.

## Agent portability

This skill lists files and reads frontmatter — any agent with file-read access
can run it. If your agent cannot list directories, ask the user to paste the
contents of `ls .agents/skills/` and the `description:` lines from each
skill's `SKILL.md`.

## Provenance

Adapted from the `find-skills` skill in
https://github.com/bytedance/deer-flow, path `skills/public/find-skills/`,
commit `a96c9c0318f5de91319ccb106fd7d54ad9ab3514`, MIT License,
Copyright (c) 2025 Bytedance Ltd. and/or its affiliates;
Copyright (c) 2025–2026 DeerFlow Authors. See `LICENSE`.
Ingenious kept the trigger patterns, the understand → search → present → adapt
structure and the "no skill found" fallback; replaced `npx skills` / `skills.sh`
and DeerFlow's install scripts with scanning `.agents/skills/` and GitHub
upstream sources; replaced DeerFlow's install instructions with `skill-creator`.
