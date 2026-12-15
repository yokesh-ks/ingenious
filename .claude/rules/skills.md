---
paths: [".agents/skills/**", ".claude/skills/**", ".claude/commands/**", ".claude/agents/**"]
---

# Skills and agent-config rules

## Project skills

New skills go in `.agents/skills/<name>/` with a symlink at `.claude/skills/<name>`.

Required for every new skill:
- `SKILL.md` with `name`, `description` (trigger-phrased), `license` frontmatter
- `LICENSE` file inside the skill folder
- Entry in `NOTICE` at the repo root
- Bullet in the `## Repository layout` section of `AGENTS.md`

Check a single skill: `python3 .agents/skills/skill-creator/scripts/check_skill.py <name>`
Check all skills: `python3 .agents/skills/skill-creator/scripts/check_skill.py`

## Commands

`.claude/commands/<name>.md` — a plain markdown file; no frontmatter required. Invoked as `/<name>`. Keep each command focused on one operation.

## Agents

`.claude/agents/<name>.md` — focused instructions for a reusable subagent role. Invoked by naming the agent in a subagent dispatch.
