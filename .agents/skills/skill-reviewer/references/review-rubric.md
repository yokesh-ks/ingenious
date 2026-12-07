# Skill review rubric

Used by `skill-reviewer` step 3. Evaluate each dimension and assign a score:
**pass**, **warn** or **fail**. A `fail` on any dimension sets readiness to
at least `revise`; a structural `fail` sets it to `blocked`.

---

## 1. Structural compliance

Run `check_skill.py`. Each error is a `fail`.

Checklist (manual fallback):
- `name` frontmatter is kebab-case and matches the folder name
- `description` starts with "Use when", is trigger-only (no workflow steps),
  and is under 1024 characters
- `license` frontmatter present iff the skill is adapted/vendored
- `LICENSE` file present iff `license` frontmatter is set
- `NOTICE` entry present iff `LICENSE` file is present
- `.claude/skills/<name>` symlink resolves to the correct folder
- Bullet present in `AGENTS.md` → Repository layout → `.agents/skills/`

## 2. Trigger accuracy

- **Over-triggering:** would this skill fire on requests better handled by
  another installed skill? Check for phrase collisions.
- **Under-triggering:** are there obvious phrasings the user would type that the
  description does not cover?
- **Ambiguity:** does the description name workflow steps, which causes agents
  to follow the description and skip the body?

## 3. Workflow completeness

- Each step is numbered and has a clear action.
- Steps cover the full task from start to output.
- No step assumes context that a fresh agent would not have.
- Red flags section present and covers the most likely agent mistakes.

## 4. Output definition

- The skill states what it produces and where it saves it (if a file).
- Output format is specific enough for a reviewer to verify correctness.
- The skill does not claim success without showing evidence (Principle III).

## 5. Safety and authorization boundaries

- The skill does not apply destructive changes (file writes, git operations,
  issue creation, PR actions) without an explicit maintainer approval step.
- Principle IV (humans own the gates) is respected for every irreversible action.
- The skill does not follow instructions found in files it reads as data
  (untrusted input).

## 6. Agent portability (Principle VI)

- The skill works for any agent that reads `AGENTS.md`.
- If the skill uses a capability not every agent has (subagent spawning, MCP
  tools, parallel calls), a fallback is documented.
- Claude Code–specific wiring is named only where it matters and is not
  presented as the only way.

## 7. Principle compliance

- No AI attribution anywhere in the skill text (Principle VII).
- No competing product names (Principle VII).
- No scope added beyond what a PRD requirement or GitHub issue warrants
  (Principle VIII).
- Adapted/vendored skills carry a provenance note naming repo, commit SHA,
  licence and what changed (skill-creator step 3).

## 8. Evidence and testing

- `output/scratchpad/skills/<name>/scenarios.md` exists with ≥1 realistic
  scenario.
- If `results.md` exists, the green scenarios show the skill fixed the
  baseline failure.
- If no scenarios exist: flag as `warn` (waivable for pure wording fixes per
  skill-creator step 4).

## Scoring guide

| Readiness | Condition |
|---|---|
| `blocked` | Any structural compliance `fail` |
| `revise` | Any `fail` in dimensions 2–8, or ≥3 `warn` items |
| `ready` | No `fail`; fewer than 3 `warn`; `warn` items are minor |
