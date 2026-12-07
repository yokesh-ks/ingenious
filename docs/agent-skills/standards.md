# Agent skill standard

Every skill in `.agents/skills/` follows two sets of rules:

1. the open [Agent Skills specification](https://agentskills.io/specification),
   so any agent that reads skills can load it (Principle VI); and
2. the Ingenious rules below, which add licensing, registration and wiring.

`.agents/skills/skill-creator/scripts/check_skill.py` checks both. CI runs
it through `scripts/check-skills.sh` (job `skills`) on every PR that touches
skills. The `skill-creator` skill is the workflow for adding or changing a
skill; this page is the rulebook it and the checker follow. For how to write
a good skill within these rules, read [authoring.md](authoring.md).

Each rule below is marked **error** (the check fails), **warning** (the
check prints advice) or **review** (no script can judge it; the reviewer or
`skill-reviewer` checks it).

## 1. Folder layout

```text
.agents/skills/<name>/
├── SKILL.md       # required: frontmatter + instructions
├── LICENSE        # required when `license` is set
├── references/    # optional: docs the agent loads on demand
├── assets/        # optional: templates, schemas, data files
└── scripts/       # optional: code the agent runs
    └── tests/     # optional: tests for those scripts
.claude/skills/<name> -> ../../.agents/skills/<name>
```

| Rule | Level |
| --- | --- |
| Every folder in `.agents/skills/` is a skill and has a `SKILL.md`. Shared material goes inside a skill, not in a loose folder. | error |
| `.claude/skills/<name>` is a relative symlink to `../../.agents/skills/<name>` and resolves. | error |
| Only `SKILL.md` is required. `references/`, `assets/` and `scripts/` are conventions; other files are allowed. | — |

## 2. Frontmatter

`SKILL.md` starts with YAML frontmatter between two `---` lines. Only the
six fields the specification defines are allowed.

| Field | Required | Rule | Level |
| --- | --- | --- | --- |
| `name` | yes | 1–64 characters; lowercase `a-z`, digits and hyphens; no hyphen at the start or end; no `--`; equals the folder name. | error |
| `description` | yes | 1–1024 characters. Says what the skill is for and when to use it. | error |
| `license` | no | SPDX identifier (`MIT`, `Apache-2.0`, `Apache-2.0 AND MIT`) or the name of a bundled licence file. | error if empty |
| `compatibility` | no | At most 500 characters. Environment needs: tools, network, intended agent. Leave it out when the skill needs nothing unusual. | error if over |
| `metadata` | no | A map of string keys to string values for anything else. | error if not a string map |
| `allowed-tools` | no | Space-separated tools the skill may use without asking (experimental; agent support varies). | error if empty |
| any other key | — | `version`, `author`, `triggers`, `dependencies` and the like are not in the specification. Move them into `metadata` or drop them. | error |

### Ingenious conventions

- The description starts with "Use when" and lists situations, user intent
  and phrasings, never the workflow. An agent that reads a workflow summary
  follows it and skips the body. **warning** (vendored skills may keep
  their upstream wording).
- Trigger phrases go inside the description ("Triggers include …"), not in
  a separate field. **error** if a `triggers` key is present.
- Tool requirements go in `compatibility` as one sentence:
  `compatibility: Requires git and the GitHub CLI (gh).` Other skills a
  skill hands off to are named in the body, not here. **review**
- Do not add `version` or `author`. Git history records both, and an author
  line on a vendored skill misstates who wrote it. **error**

### YAML gotchas

The checker reads a strict subset of YAML with no third-party library, and
rejects anything a real YAML parser would read differently:

- A plain (unquoted) value cannot contain `: ` or ` #`. ` #42` starts a
  YAML comment and silently cuts the description short; agents then see
  only the part before it. Wrap such values in double quotes and escape
  inner `"` as `\"`.
- Quote values that start with `[`, `{`, `*`, `&`, `!`, `%`, `@`, `` ` ``,
  `|` or `>`, or that look like a number or boolean (`"1.0"`, `"yes"`).
- Lists are not allowed: every spec field is a string, and `metadata` is a
  one-level map.
- Folded (`>`, `>-`) and literal (`|`, `|-`) block values are allowed for
  long descriptions.

## 3. Body

The specification sets no format for the body. It is loaded whole when the
skill activates, so every line competes for the agent's context.

| Rule | Level |
| --- | --- |
| The body is not empty. | error |
| `SKILL.md` stays under 500 lines and about 5,000 tokens (estimated as characters ÷ 4). Move detail into `references/`. | warning |
| It holds what the agent would get wrong without it: project conventions, non-obvious steps, gotchas. It does not explain what the agent already knows. | review |
| It gives a default rather than a menu of equal options, and says *why* a rule exists. | review |
| Ingenious skills use these sections where they fit: purpose, when not to use it, numbered workflow, outputs with paths, gotchas or red flags, and for adapted skills a Provenance note. | review |
| A skill that relies on a capability not every agent has (subagents, parallel tool calls, a specific MCP server) says what to do without it (Principle VI). | review |
| No AI attribution anywhere (Principle VII). | review; `commit-msg` hook for commits |

## 4. Files and links

| Rule | Level |
| --- | --- |
| Every relative Markdown link in every `.md` file of the skill resolves **relative to the file that contains it**. From `SKILL.md` that means the skill folder: `references/x.md`, `scripts/y.py`, `../other-skill/SKILL.md`, `../../../docs/PRD.md`. A repository-root path such as `docs/PRD.md` is broken. Links inside code spans and fences, URLs and `#anchors` are not checked. | error |
| `SKILL.md` links each supporting file directly (one level deep) and says when to load it: "Read `references/errors.md` if the API returns 4xx", not "see references/". | review |
| Commands in code blocks use paths a reader can run. Commands in this repository run from the repository root, so they spell the full path: `python3 .agents/skills/<name>/scripts/x.py`. | review |

## 5. Scripts

| Rule | Level |
| --- | --- |
| Run through the interpreter (`python3 scripts/x.py`), never by bare path, so the executable bit does not matter. | review |
| Never prompt for input: agents run non-interactive shells. Take input from flags, environment variables or stdin. | review |
| `--help` prints a short description, the flags and an example. | review |
| Data goes to stdout (JSON or another structured format where it will be parsed), progress and diagnostics to stderr. | review |
| Errors say what went wrong and what to do next; exit codes are documented. | review |
| Anything destructive or outward-facing has `--dry-run` and needs an explicit flag to act. | review |
| Standard library only unless `docs/PRD.md` §8 or a recorded reason allows more (Principle VIII). | review |
| Tests for a script live in `scripts/tests/` and run with `python3 -m pytest .agents/skills/<name>/scripts/tests`. | review |

## 6. Licensing and registration

| Rule | Level |
| --- | --- |
| A `license` field has a `LICENSE` file beside `SKILL.md`, and a `LICENSE` file has a `license` field. | error |
| A skill Ingenious wrote has `license: Apache-2.0` with a byte-for-byte copy of the root `LICENSE` and no `NOTICE` entry. | error |
| An adapted or vendored skill keeps the upstream `LICENSE` unchanged and has a `NOTICE` entry worded like the `adhd` one: `- .agents/skills/<name>/ is derived from <url>, Copyright (c) <holder>, under the <licence>. See .agents/skills/<name>/LICENSE.` | error |
| `AGENTS.md` has a `` - `<name>/`: `` bullet under `.agents/skills/`, naming the upstream source for adapted skills. | error |
| The name does not shadow a built-in agent command (`init`, `review`, `code-review`, `security-review`, `simplify`, `run`, `help` and others listed in the checker). | error |
| Licences must be OSI-approved and compatible with Apache-2.0 distribution; see [`skill-creator/references/licensing.md`](../../.agents/skills/skill-creator/references/licensing.md). | review |

## 7. Testing a skill

A skill is tested like code;
[`skill-creator/references/testing-skills.md`](../../.agents/skills/skill-creator/references/testing-skills.md)
has the templates and [authoring.md](authoring.md#7-test-it) the reasoning.

1. **Baseline (red).** Run 1–3 realistic scenarios with a fresh agent that
   does not have the skill and record what it gets wrong. If it gets
   everything right, the skill is not needed.
2. **Trigger evals.** About 20 queries, half that should load the skill and
   half near-misses that share its keywords. Run each three times; revise
   the description from a 60% train split and judge it on the 40% held
   back.
3. **Green.** Rerun the scenarios with the skill and close each loophole
   the agent finds.
4. **Check.** `check_skill.py` reports no errors.

Results go in `output/scratchpad/skills/<name>/` (Git-ignored) and are
summarised under a `## Scenarios` heading in the PR, which CI's `pr-body`
check requires for skill PRs.

## 8. Running the checks

```bash
python3 .agents/skills/skill-creator/scripts/check_skill.py <name>
```

[validation.md](validation.md) explains every message the checker prints,
how to fix it, how CI runs it and how to change the checker.

## Sources

- [Agent Skills specification](https://agentskills.io/specification)
- [Skill creation guides](https://github.com/agentskills/agentskills/tree/main/docs/skill-creation):
  best practices, optimising descriptions, evaluating skills and using
  scripts. Ingenious borrows their ideas, not their text.
