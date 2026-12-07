---
name: skill-creator
description: Use when adding a project skill to this repository, whether written from scratch, adapted from another repository's skill, or vendored (copied) from one; when renaming or relicensing a skill in .agents/skills/; or when asked to check whether an existing project skill is set up correctly. Triggers include "add the X skill", "port this skill", "vendor this skill", "make a skill for Y", and "is the X skill compliant".
license: MIT
compatibility: Requires git and Python 3.9+.
---

# Skill creator

The standard way to bring a skill into Ingenious so it ends up correctly placed,
linked, licensed, recorded and tested. A skill is only finished when every
step below is done; a `SKILL.md` on its own is not a finished skill.

Every project skill follows the open
[Agent Skills specification](https://agentskills.io/specification) plus the
Ingenious rules in
[docs/agent-skills/standards.md](../../../docs/agent-skills/standards.md).
Read that document when a rule here is unclear; `scripts/check_skill.py`
enforces both. When the checker prints a message you do not understand,
read [validation.md](../../../docs/agent-skills/validation.md); for how to
make a skill trigger and help, read
[authoring.md](../../../docs/agent-skills/authoring.md).

Treat a skill like code: watch an agent fail without it before you write it,
then watch the same agent succeed with it.

## When not to use it

- Editing the body of an existing skill without changing its name, licence
  or source: follow the test steps (5 and 10) only.
- Personal or user-level skills outside this repository.
- Packaging skills for distribution or a marketplace (out of scope).
- Conventions that a script or lint rule can enforce: automate them instead.

## Workflow

Work through every step in order. Steps marked (b, c) apply only to adapted
and vendored skills.

### 0. Capture intent (new skills only)

Before writing anything, ask the user four questions:

1. **Problem** — what does an agent do wrong today without this skill?
2. **Success** — what should it do differently once the skill exists?
3. **Boundaries** — what should the skill explicitly *not* do?
4. **Edge cases** — what requests look similar but should not trigger it?

If the user cannot answer question 1, the skill is probably not needed yet.
Stop and say so. A skill built to satisfy a vague hunch will be ignored or
misfire.

For adapted (b) and vendored (c) skills, skip this step — the upstream
source answers these questions. Jump to step 1.

### 1. Classify the request

| Type | Meaning | Example |
| --- | --- | --- |
| (a) new | Written from scratch for Ingenious. | A skill for Ingenious release notes. |
| (b) adapted | Rewritten for Ingenious using an upstream skill's ideas or text. | `skill-creator` itself, from superpowers `writing-skills`. |
| (c) vendored | Copied with minimal change, keeping upstream wording. | `adhd`. |

If any upstream text survives, it is (b) or (c), never (a). If you change
more than paths, frontmatter and Ingenious-specific cross-references, it is (b).

### 2. Check the name

The name is the folder name and the frontmatter `name`. It must:

- be 1–64 characters of lowercase letters, digits and single hyphens, not
  starting or ending with a hyphen (`^[a-z0-9]+(-[a-z0-9]+)*$`; spec);
- be a verb-noun or noun-noun phrase that says what the skill is for
  (`skill-creator`, `release-notes`), not a vague word (`helper`, `utils`);
- not match an existing folder in `.agents/skills/` or `.claude/skills/`;
- not shadow a built-in agent command or bundled skill. Check the slash
  commands and skills your agent lists for this session. Known clashes
  include `init`, `review`, `code-review`, `security-review`, `simplify`,
  `loop`, `schedule`, `run`, `compact`, `config`, `memory`, `help`,
  `agents`, `hooks`, `mcp`, `model`, `status` and `doctor`.

A vendored skill keeps its upstream name unless it fails this check; then
rename it and say so in the provenance note.

### 3. Pin provenance (b, c)

Record, before copying anything:

- upstream repository URL;
- full commit SHA (resolve a branch or tag to a SHA; never pin `main`);
- path of the skill in that repository;
- licence (SPDX identifier) and the exact copyright line from its `LICENSE`.

Then check the licence against
[references/licensing.md](references/licensing.md). If it is not
OSI-approved, or conflicts with Apache 2.0 distribution (for example the
Commons Clause, a non-commercial clause, or no licence at all), stop. Tell
the user which licence it is and why Ingenious cannot ship it, and offer to
write a new skill (a) from the ideas instead, without copying text.

If the upstream skill has no `LICENSE` of its own, use the repository's
root `LICENSE`.

### 4. Baseline test (red)

Required. Write 1–3 realistic scenarios in
`output/scratchpad/skills/<name>/scenarios.md`, run each with a fresh agent
that does not have the skill, and record what it did wrong, verbatim where
possible. Use the template and per-type guidance in
[references/testing-skills.md](references/testing-skills.md).

If you cannot start a fresh agent yourself, still write `scenarios.md`,
hand the scenarios to the user to run, and do not report them as passed.

If the baseline agent does everything right, the skill is not needed as
written. Stop and tell the user.

The maintainer may waive steps 5 and 10 for a pure wording fix (typos,
links, formatting). Record the waiver in the commit message. Nothing else
skips them.

### 5. Write the skill

Create `.agents/skills/<name>/SKILL.md` from
[references/skill-template.md](references/skill-template.md).

- **Frontmatter:** only the six spec fields. `name` (equal to the folder
  name) and `description` are required. Add `license` for (b, c), and
  `compatibility` (at most 500 characters) only when the skill needs
  something most environments lack, such as `gh` or Rust. Put anything
  else under `metadata` as quoted string values; never add other top-level
  keys (`version`, `author`, `triggers`, `dependencies`), which fail the
  check. Quote a value that contains `: ` or ` #`, or YAML reads it wrong:
  ` #42` silently cuts the description short.
- **Description:** says only when to use the skill. Start with "Use
  when …", then the user's intent, symptoms and phrasings a user would
  type, including ones that do not name the domain. Never summarise the
  workflow: an agent that reads a summary follows it and skips the body.
  Keep it under 1024 characters (spec limit). A vendored skill keeps its
  upstream description unless it fails to trigger.

  **Validate the description** before moving on. Write about 20 eval
  queries, half that should trigger the skill and half near-misses that
  share its keywords but need something else. Run each through a fresh
  agent and note whether it loaded the skill. If a near-miss triggers, the
  description is too broad; if a should-trigger query does not, it is too
  narrow. Fix the concept, not the exact words of the failing query. Record
  the queries and results in `output/scratchpad/skills/<name>/scenarios.md`.
  [references/testing-skills.md](references/testing-skills.md) has the
  format.
- **Body (a, b):** the spec sets no format. Ingenious skills use: purpose,
  when not to use it, numbered workflow, outputs with paths, gotchas or red
  flags, and for (b) a provenance note at the bottom. Add only what an agent
  would get wrong without the skill; cut what it already knows.
- **Body (c):** keep the upstream text. Change only paths that would break
  in Ingenious and cross-references to skills Ingenious does not have.
- **Size:** keep `SKILL.md` under 500 lines and about 5,000 tokens (spec).
  Move heavy reference material into `references/`, templates and data into
  `assets/`, and reusable code into `scripts/`. Link each from `SKILL.md`
  one level deep, with the condition for loading it ("Read
  `references/x.md` if the API returns 4xx"), not "see references/".
- **Paths:** write links relative to the file that holds them, so from
  `SKILL.md` they start at the skill folder (`references/x.md`,
  `../other-skill/SKILL.md`, `../../../docs/PRD.md`). Repository-root paths
  such as `docs/PRD.md` break the link check.
- **Scripts:** run them through their interpreter (`python3 scripts/x.py`),
  never by bare path. They must not prompt (agents cannot answer), must
  print usage with `--help`, write data to stdout and diagnostics to
  stderr, fail with a message that says what to do, and offer `--dry-run`
  before anything destructive.
- **Writing style:** read
  [references/writing-for-agents.md](references/writing-for-agents.md)
  before writing the description or body. It covers context pointers,
  the information hierarchy, completion criteria, leading words and
  pruning. In short:
  - Explain *why* a constraint exists rather than issuing a bare command.
    "Never skip the baseline test — an agent that skips it cannot know
    whether the skill actually helps" teaches; "NEVER SKIP" does not.
  - Keep instructions lean. If the same instruction appears in two steps,
    extract it to a `references/` file and link it.
  - Use plain prose for reasoning, numbered steps for sequence, and tables
    only for comparisons. Avoid nested bullets deeper than two levels.
  - Name the consequence of getting it wrong, not just the rule. An agent
    that understands the consequence can handle edge cases the rule didn't
    anticipate.
  - **Principle of Least Surprise:** before including a step that modifies
    files, calls external services, or deletes anything, ask: would an
    agent following this skill be surprised by that side effect? If yes,
    add an explicit warning or a confirmation gate.

- **Agent-agnostic (Principle VI):** write for any agent. If the skill
  relies on a capability not every agent has (subagent spawning, parallel
  tool calls, built-in code review, specific MCP tools), it MUST document
  a fallback: what to do when the capability is absent. Place it in an
  "Agent portability" section or inline next to the step that needs it.
  Name Claude Code-specific behaviour only where it matters, and say so.
- **No AI attribution** anywhere in the skill.

### 6. Link it

```bash
ln -s ../../.agents/skills/<name> .claude/skills/<name>
ls -l .claude/skills/<name>
ls .claude/skills/<name>/SKILL.md
```

The link must be relative and the last command must succeed.

### 7. Licensing

**In-house skill (a):** add `license: Apache-2.0` to the frontmatter and
copy the root `LICENSE` file into `.agents/skills/<name>/LICENSE` byte for
byte. No `NOTICE` entry.

```bash
cp LICENSE .agents/skills/<name>/LICENSE
```

**Adapted or vendored skill (b, c):**

- Copy the upstream `LICENSE` into `.agents/skills/<name>/LICENSE`
  unchanged, byte for byte.
- Add a `NOTICE` entry, in the list of third-party material and before the
  `docs/reference/` entry, using the template in
  [references/licensing.md](references/licensing.md). Match the existing
  `adhd` entry's wording and wrapping exactly.

### 8. Register it

Add a bullet under `AGENTS.md` → Repository layout → `.agents/skills/`:

```markdown
  - `<name>/`: <one-line purpose>.
```

For (b, c) append the source, as the `adhd` bullet does:
`adapted from <url> (MIT, see its `LICENSE`)` or `vendored from <url> …`.
If the skill should be picked up from the front door, add it to the
**Front door** section too.

### 9. Green test

Required (unless waived in step 5). Rerun the step 5 scenarios with a fresh
agent that has the skill. For each failure, tighten the skill and rerun.
Record before and after for each scenario in
`output/scratchpad/skills/<name>/results.md`, and summarise it in the PR
description under a `## Scenarios` heading. CI's `pr-body` check fails a
`feat(skills):` PR without that heading; a waiver from step 5 goes there.

### 10. Check and commit

Run the checker and fix every error:

```bash
python3 .agents/skills/skill-creator/scripts/check_skill.py <name>
```

Errors (spec field rules, broken links, symlink, licence, `NOTICE`,
`AGENTS.md`) must be zero. Warnings (size, a description that does not
start with "Use when") need a reason in the PR if you leave them.

Commit with `[#N]: add <name> skill`, where N is the issue number. For
(b, c) name the upstream URL and commit SHA in the body. No
`Co-Authored-By` trailers, "Generated with" lines or SOP footers.

## Check mode

When asked whether an existing skill is compliant, change nothing. Run
`python3 .agents/skills/skill-creator/scripts/check_skill.py <name>` (or with
no argument for every skill), then review what the script cannot judge:

- the request type you would classify it as, and whether its provenance
  matches (step 3);
- whether the description is trigger-only (step 6); vendored skills keep
  upstream wording, so report this as advice, not a failure;
- whether the body has the required sections for its type.

Report each item as compliant, warning or error, with the fix for each
non-compliant item. Do not fix anything until the user asks.

## Outputs

- `.agents/skills/<name>/SKILL.md`, plus `references/`, `scripts/` and
  (b, c) `LICENSE` as needed.
- `.claude/skills/<name>` symlink.
- (b, c) `NOTICE` entry.
- `AGENTS.md` bullet.
- `output/scratchpad/skills/<name>/scenarios.md` and `results.md`
  (Git-ignored; summarised in the PR).

## Common rationalisations

| Excuse | Reality |
| --- | --- |
| "The skill is obviously clear." | Clear to the author is not clear to another agent. Run the scenario. |
| "It's vendored, so upstream tested it." | Upstream tested it in their harness, not Ingenious's. Run the scenario. |
| "It's just a reference skill." | References have gaps. Test that an agent finds and applies the right part. |
| "I'll test it if problems come up." | Problems show up as agents silently ignoring the skill. Test first. |
| "The licence is probably fine." | Read the `LICENSE` file. "Probably" is how the Commons Clause gets shipped. |
| "NOTICE and AGENTS.md can follow later." | They are part of the skill. A later fix is what this skill exists to stop. |
| "The description should explain the steps." | Then agents follow the description and skip the body. Triggers only. |

## Red flags

Stop and go back a step if you notice any of these:

- writing `SKILL.md` before the baseline scenario (step 5) has run;
- a provenance pin of `main`, `master` or a tag instead of a SHA;
- a `license` field with no `LICENSE` file beside it, or the reverse;
- a `NOTICE` entry worded differently from the `adhd` one;
- a symlink that is absolute or does not resolve;
- a description that lists the workflow steps;
- a frontmatter key outside the six spec fields;
- a link written from the repository root instead of from the file;
- naming a competing product in `docs/PRD.md` while describing the skill.

## Provenance

Adapted from the `writing-skills` skill in
https://github.com/obra/superpowers, path `skills/writing-skills/`, commit
`2ce8aa15d05bd57213e6f746f953aafb7ded7a8b`, MIT License, Copyright (c) 2025
Jesse Vincent. See `LICENSE`. Ingenious kept the test-first cycle, skill types,
the description rule, file organisation and the rationalisations table;
it dropped the plugin packaging and cross-references, and lets the
maintainer waive tests for pure wording fixes. The frontmatter, size, path
and description-testing rules follow the Agent Skills specification and
skill-creation guides at https://agentskills.io (ideas only, no copied
text).
