# Validating skills

`check_skill.py` is the single validator for project skills. It applies the
rules in [standards.md](standards.md): the Agent Skills specification first,
then the Ingenious rules. This page covers how to run it, what each message
means and how to fix it, and how to change the checker itself.

## Running it

```bash
# one or more skills
python3 .agents/skills/skill-creator/scripts/check_skill.py write-commit pr-gate

# every folder in .agents/skills/
python3 .agents/skills/skill-creator/scripts/check_skill.py

# what CI runs (job `skills`); same checks, stable entry point
scripts/check-skills.sh

# every CI check, skills included
scripts/check-all.sh
```

It runs from anywhere inside the repository (it finds the root with
`git rev-parse`) and needs only Python 3.9 or later; no packages.

Output lists each skill with one line per check:

```text
Skill: write-commit
  ✅ name is valid
  ✅ only spec fields
  ✅ name matches folder
  ✅ description is 259 characters
  ✅ body is 236 lines, about 1661 tokens
  ✅ relative links resolve
  ✅ .claude/skills/write-commit resolves
  ✅ license 'Apache-2.0' has .agents/skills/write-commit/LICENSE
  ✅ Ingenious's own Apache-2.0 licence (no NOTICE entry needed)
  ✅ registered in AGENTS.md

Skills: 1  Errors: 0  Warnings: 0
```

| Exit code | Meaning |
| --- | --- |
| 0 | No errors (warnings may be present) |
| 1 | At least one ❌ error |
| 2 | No `.agents/skills/` folder |

## When it runs

| Where | What triggers it |
| --- | --- |
| CI, job `skills` in `.github/workflows/repo-hygiene.yml` | A PR or push to `main` that changes `.agents/skills/**`, `.claude/skills/**`, `AGENTS.md`, `NOTICE` or `scripts/check-skills.sh` |
| `scripts/check-all.sh` | Every local run |
| `skill-creator` | Step 10, before committing a skill |
| `skill-reviewer` | First step of a review; each error is a `fail` |
| `pr-gate`, `verify-before-done` | When a change touches `.agents/skills/` |

Separately, `node scripts/check-links.mjs` (job `links`) checks relative
links across `AGENTS.md`, `README.md`, `docs/**` and `.agents/skills/**`, so
a broken skill link fails both jobs.

## Messages and fixes

### Frontmatter can't be read

These come out as `❌ frontmatter: …`, and the field checks after them are
skipped until the frontmatter parses.

| Message | Cause | Fix |
| --- | --- | --- |
| `SKILL.md must start with a '---' frontmatter line` | Text, a blank line or a BOM before the first `---` | Make `---` the very first line |
| `frontmatter has no closing '---' line` | The second `---` is missing | Add `---` after the last field |
| `'description': unquoted value contains ' #' (a YAML comment); quote it` | YAML treats any whitespace then `#` as the start of a comment, so everything after it is lost | Wrap the value in double quotes |
| `'description': unquoted value contains ': '; quote it or use '>'` | YAML reads `key: value` inside the value as a nested map | Wrap in double quotes, or use a `>-` block |
| `'<field>': value starts with '<c>'; quote it` | The value starts with a YAML indicator (`[`, `{`, `*`, `&`, `!`, `%`, `@`, `` ` ``, `#`, `,`, `- `) | Wrap in double quotes |
| `'<field>': '<value>' is not a string; quote it` | YAML would read the value as a number, boolean, null, date, or sexagesimal (`1.0`, `yes`, `~`, `2024-01-01`, `1:30`, `0b101`) | Quote it: `"2024-01-01"` |
| `'<field>': lists are not allowed; the spec fields are strings` | A list such as `triggers:` or `dependencies:` | Fold triggers into the description; turn tool needs into a `compatibility` sentence |
| `'<field>': quoted value must open and close on one line` | A quoted string spans lines | Keep it on one line, or use a `>-` block |
| `stray " inside double-quoted value; write \"` | An unescaped `"` inside `"…"` | Escape it as `\"` |
| `stray ' inside single-quoted value; write ''` | An unescaped `'` inside `'…'` | Double it: `''` |
| `unsupported escape '\x'` | An escape other than `\\ \" \n \t \/ \0` | Remove the backslash or use a block scalar |
| `block indicator '…' not supported; use > or \|` | Indicators such as `>+` or `\|2` | Use `>`, `>-`, `\|` or `\|-` |
| `line N: expected 'key: value', got …` | A line that is not a field, such as a stray word | Fix or remove the line |
| `line N: unexpected indentation` | An indented line with no field above that takes a block | Remove the indent, or attach it to `metadata` or a block scalar |
| `line N: tab indentation is not allowed in YAML` | Tabs used for indentation | Use spaces |
| `line N: duplicate key '<key>'` | The same field twice | Keep one |
| `'<field>': value is empty` | `key:` with nothing after it | Give a value or remove the field |
| `'metadata': expected '  key: value' lines, got …` | Something other than `key: value` pairs under `metadata` | One indented `key: value` per line, one level only |
| `'metadata': metadata key indentation is inconsistent` | Metadata keys are not all indented by the same number of spaces | Pick one indent depth (two spaces is conventional) and use it for every key |
| `'<field>': bare '-' is a list indicator; quote the value` | A plain `-` value is a YAML list indicator | Quote it: `"-"` |

The checker accepts a strict subset of YAML using only the standard library.
It rejects constructs that could be read differently by a full YAML parser
(booleans, numbers, dates, sexagesimal) rather than accepting and silently
mis-typing them.

### Specification rules

| Message | Fix |
| --- | --- |
| `fields not in the spec: version, author, …` | Remove them, or move them under `metadata` as quoted strings. Only `name`, `description`, `license`, `compatibility`, `metadata` and `allowed-tools` are allowed. |
| `required field 'name' is missing` / `'description'` | Add the field. |
| `name '<x>' must be 1-64 lowercase letters, digits and single hyphens, …` | Rename the folder (and the field) to match `^[a-z0-9]+(-[a-z0-9]+)*$`, at most 64 characters. |
| `name '<x>' does not match folder '<y>'` | Make the `name` field equal the folder name. |
| `description must be a non-empty string` | Write the description. |
| `description is N characters (max 1024)` | Shorten it: cut workflow detail and duplicate triggers first. |
| `compatibility is N characters (max 500)` | Shorten it to the tools and access the skill really needs. |
| `'license' must be a non-empty string` (also `compatibility`, `allowed-tools`) | Give a value or remove the field. |
| `'metadata' must be a map of string keys to string values` | Use an indented `key: value` block. |
| `SKILL.md has no instructions after the frontmatter` | Write the body. |
| `.agents/skills/<name>/SKILL.md not found` | Every folder in `.agents/skills/` must be a skill; add `SKILL.md` or move the folder's contents into a skill. |

### Ingenious rules

| Message | Fix |
| --- | --- |
| `broken relative link <file>:<line>: <target> (paths are relative to the file)` | Rewrite the link relative to the file that holds it. From `SKILL.md`: `references/x.md`, `../other-skill/SKILL.md`, `../../../docs/PRD.md`. A link written from the repository root (`docs/PRD.md`) is the usual cause. If the target was renamed, point to the new name; if it never existed, remove the link. |
| `name '<x>' clashes with a built-in agent command` | Choose another name; built-ins win and the skill would never load. |
| `.claude/skills/<name> symlink is missing` | `ln -s ../../.agents/skills/<name> .claude/skills/<name>` |
| `.claude/skills/<name> points to '<t>', expected '../../.agents/skills/<name>'` | Remove the link and recreate it with the relative path above. |
| `.claude/skills/<name> does not resolve` | The target folder or its `SKILL.md` is missing. |
| `license '<x>' set but …/LICENSE is missing` | Add the licence file: the upstream `LICENSE` unchanged, or a copy of the root `LICENSE` for an Ingenious skill marked `Apache-2.0`. |
| `…/LICENSE exists but frontmatter has no license field` | Add the matching `license` field, or remove the file if the skill is Ingenious's own. |
| `NOTICE has no entry for .agents/skills/<name>/ (needed for third-party licence '…')` | Add a NOTICE entry worded like the `adhd` one (see [standards.md](standards.md#6-licensing-and-registration)). If the skill is in fact Ingenious's own, set `license: Apache-2.0` and copy the root `LICENSE` byte for byte instead — the checker then skips the NOTICE check. |
| `NOTICE entry for .agents/skills/<name>/ lacks: …` | The NOTICE entry exists but is missing a required part — the derivation URL, copyright holder, licence name or `See <name>/LICENSE.` line. Add the missing parts following the `adhd` entry's wording. |
| ``no `<name>/` bullet under .agents/skills/ in AGENTS.md`` | Add `` - `<name>/`: <purpose> `` under `.agents/skills/` in `AGENTS.md`. |

### Warnings

Warnings do not fail CI. Leave one only with a reason in the PR.

| Message | What to do |
| --- | --- |
| `description should start with "Use when" (Ingenious convention)` | Reword it, unless it is a vendored skill keeping its upstream wording. |
| `body is N lines (spec advises under 500); move detail into references/` | Move long reference material, rarely used modes or templates out of `SKILL.md`, linked with when to load them. |
| `body is about N tokens (spec advises under 5000); …` | As above. Tokens are estimated as characters ÷ 4. |

## What the checker cannot judge

Some rules need a person or the `skill-reviewer` skill:

- whether the description triggers on the right requests (run the trigger
  evals in [authoring.md](authoring.md#7-test-it));
- whether the body adds what the agent lacks and gives defaults, not menus;
- whether scripts follow the script rules in
  [standards.md](standards.md#5-scripts);
- whether the `compatibility` sentence is true;
- whether a licence is acceptable and the provenance is accurate.

## Second opinion

The specification publishes a reference validator,
[`skills-ref`](https://github.com/agentskills/agentskills/tree/main/skills-ref),
with `skills-ref validate <skill-folder>`. It checks the frontmatter only. It
is a third-party install, so it is not part of CI; if you use it and it
disagrees with `check_skill.py`, treat that as a checker bug.

## Changing the checker

The code is
[`check_skill.py`](../../.agents/skills/skill-creator/scripts/check_skill.py)
and its tests are in
[`scripts/tests/`](../../.agents/skills/skill-creator/scripts/tests/).

1. Change the rule in [standards.md](standards.md) first, marking it error,
   warning or review.
2. Add a failing test in `test_check_skill.py`, then change the checker.
3. Add the new message to the tables above.
4. Run the tests and the checker over every skill:

   ```bash
   python3 -m pytest .agents/skills/skill-creator/scripts/tests
   python3 .agents/skills/skill-creator/scripts/check_skill.py
   ```

5. If the new rule fails existing skills, fix them in the same change so
   CI stays green.

Keep it standard-library only (Principle VIII). The tests compare the
parser with PyYAML when PyYAML happens to be installed, and skip that test
otherwise.
