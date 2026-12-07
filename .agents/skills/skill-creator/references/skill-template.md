# Skill template

Copy the block below into `.agents/skills/<name>/SKILL.md` and replace every
`<…>` placeholder. Delete lines marked "(b, c only)" and the Provenance
section for new skills. A vendored skill (c) keeps its upstream body; fix
only its frontmatter so it passes the check.

````markdown
---
name: <name, same as the folder>
description: Use when <situation>, <symptom> or <trigger phrase>. <More triggers: errors, file names, things a user would type, even without naming the domain.>
license: Apache-2.0  # in-house (a): copy root LICENSE here; adapted/vendored (b, c): upstream SPDX id
compatibility: Requires <tool, e.g. the GitHub CLI (gh)>. # only if most environments lack it
---

# <Title>

<One or two sentences: what this skill is for and the core principle.>

## When not to use it

- <Nearby situation where another skill or a direct answer is better.>

## Workflow

1. **<Step>.** <What to do, and how to tell it is done.>
2. **<Step>.** <…> Read [references/<file>.md](references/<file>.md) if <condition>.

## Outputs

- `<path>`: <what is written there>.

## Gotchas

- <A fact about this repository or tool that defies a reasonable assumption.>

## Red flags

- <Sign that the agent is going off the rails, and what to do instead.>

## Provenance

Adapted from <skill> in <upstream URL>, path `<path>`, commit `<full SHA>`,
<licence>, <copyright line>. See `LICENSE`. <One sentence on what Ingenious
kept and what it changed.>
````

Remove the `# (b, c only)` and `# only if …` comments when you fill the
template in: they are notes for you, and the checker reads `license` and
`compatibility` as plain strings.

## Frontmatter rules

The Agent Skills specification allows only these top-level keys:

| Field | Required | Rule |
| --- | --- | --- |
| `name` | yes | 1–64 lowercase letters, digits and single hyphens; no hyphen at either end; equals the folder name. |
| `description` | yes | 1–1024 characters; what the skill does and when to use it. Ingenious: starts with "Use when". |
| `license` | no | SPDX id or the name of a bundled licence file. Ingenious: needs a `LICENSE` file beside `SKILL.md`. |
| `compatibility` | no | At most 500 characters; environment needs (tools, network, intended agent). |
| `metadata` | no | Map of string keys to string values, for anything else. Quote numbers: `version: "1.0"`. |
| `allowed-tools` | no | Space-separated pre-approved tools (experimental; support varies by agent). |

Quote a value in double quotes if it contains `: ` or ` #`, starts with a
YAML indicator (`[`, `{`, `*`, `&`, `!`, `%`, `@`, `` ` ``, `|`, `>`), or
looks like a number or boolean.

## Description checklist

A description passes when all of these hold:

- It starts with "Use when".
- It names situations, user intent, symptoms or phrases, not steps.
- It does not say how the skill works ("spawns", "runs", "then", "first …
  then …", numbered phases).
- It is under 1024 characters.
- It is written about the situation, not to the agent ("Use when …", not
  "You should …").
- Near-miss requests that share its keywords would not match it.

Example, failing: "Classifies the request, checks the name, pins provenance
and writes the skill." This is a workflow summary; agents follow it and skip
the body.

Example, passing: "Use when adding a project skill to this repository … or
when asked to check whether an existing project skill is set up correctly."

## Skill types

Choose the type before writing the body; it decides what the body stresses
and how you test it (see [testing-skills.md](testing-skills.md)).

| Type | What it is | Body stresses |
| --- | --- | --- |
| Technique | Concrete steps to follow. | Numbered workflow, one worked example. |
| Pattern | A way of thinking about a problem. | When it applies, when it doesn't, a counter-example. |
| Reference | Facts to look up: APIs, commands, formats. | Fast retrieval: tables, headings, `references/` files. |
| Discipline | A rule agents are tempted to break. | The rule, a rationalisations table, red flags. |

## File organisation

```text
<name>/
  SKILL.md        # required; under 500 lines and ~5,000 tokens
  LICENSE         # needed whenever `license` is set
  references/     # material loaded on demand: specs, API notes, long examples
  assets/         # templates, schemas and data files used in output
  scripts/        # reusable tools, run through their interpreter
```

Keep the workflow, gotchas and short examples (under ~50 lines) inline.
Link each supporting file from `SKILL.md` directly (one level deep, no
chains of references) with a sentence saying when to read or run it. Write
every link relative to the file that holds it.
