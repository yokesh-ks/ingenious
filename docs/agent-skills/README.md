# Agent skills

A skill is a folder of instructions, and optionally scripts and reference
files, that a coding agent loads when a task matches it. Ingenious keeps its
project skills in `.agents/skills/`, in the open
[Agent Skills](https://agentskills.io/specification) format, so any agent
that reads `AGENTS.md` can use them (Principle VI).

This folder documents how those skills are built and checked. The skills
themselves are listed in `AGENTS.md` under `.agents/skills/`, and grouped by
development area in
[docs/process/skill-ecosystem.md](../process/skill-ecosystem.md).

## Pages

| Page | Read it when |
| --- | --- |
| [standards.md](standards.md) | You need the rules: layout, frontmatter, body, links, scripts, licensing, registration, and which ones fail CI |
| [authoring.md](authoring.md) | You are writing or improving a skill and want it to trigger reliably and actually help |
| [validation.md](validation.md) | The checker printed something you need to fix, or you want to change the checker |

## Where things live

```text
.agents/skills/<name>/          the skill (source of truth)
  SKILL.md                      frontmatter + instructions
  LICENSE                       when the frontmatter has `license`
  references/ assets/ scripts/  loaded or run on demand
.claude/skills/<name>           relative symlink, so Claude Code finds it
AGENTS.md                       one bullet per skill under .agents/skills/
NOTICE                          one entry per adapted or vendored skill
```

Tools that support skills:

| Tool | Path | Use |
| --- | --- | --- |
| `skill-creator` skill | `.agents/skills/skill-creator/` | Add, adapt, vendor, rename or check a skill |
| `check_skill.py` | `.agents/skills/skill-creator/scripts/` | Validate skills against the standard |
| `scripts/check-skills.sh` | `scripts/` | CI entry point for the checker (job `skills`) |
| `skill-reviewer` skill | `.agents/skills/skill-reviewer/` | Judge quality the checker cannot: triggers, workflow, safety |
| `find-skills` skill | `.agents/skills/find-skills/` | See whether a skill already exists before writing one |

## Lifecycle of a skill

1. **Need.** An agent repeatedly gets a task wrong. Check `find-skills`
   first; a script or CI check may be the better fix.
2. **Issue.** Skills are process tooling, so they trace to a GitHub issue,
   not to the PRD (Principle I).
3. **Baseline.** Run realistic scenarios without the skill and record the
   failures ([authoring.md](authoring.md#7-test-it)).
4. **Write.** Follow `skill-creator`; write the description and body as in
   [authoring.md](authoring.md).
5. **Check.** `check_skill.py` reports no errors
   ([validation.md](validation.md)).
6. **Test.** Trigger evals and the green run, summarised under
   `## Scenarios` in the PR.
7. **Review and merge.** The maintainer approves (Principle IV).
8. **Maintain.** Add gotchas when agents slip, rerun trigger evals when the
   skill misfires, and retire skills nobody uses.

## Quick reference

```bash
# check one skill, or all of them
python3 .agents/skills/skill-creator/scripts/check_skill.py [<name>]

# the checker's tests
python3 -m pytest .agents/skills/skill-creator/scripts/tests

# every CI check
scripts/check-all.sh

# link a new skill for Claude Code
ln -s ../../.agents/skills/<name> .claude/skills/<name>
```

Minimal valid `SKILL.md`:

```markdown
---
name: release-notes
description: Use when drafting release notes from merged PRs, such as "write the release notes" or "what changed since v0.3".
---

# Release notes

1. ...
```

## History

- **2026-12:** skills moved to the Agent Skills specification. The
  non-spec frontmatter keys `version`, `author`, `triggers` and
  `dependencies` were removed (tool needs became `compatibility`),
  descriptions containing ` #` were quoted so YAML no longer cut them
  short, links were made relative to their files, and the checker was
  rewritten to enforce the specification.
