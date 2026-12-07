# Writing a good skill

[standards.md](standards.md) says what a skill must look like. This page is
about what makes one *work*: an agent loads it at the right moment, follows
it, and does better than it would have without it.

The `skill-creator` skill walks through the mechanics (name, symlink,
licence, registration). Read this page first when the skill is new or when
an existing one misfires.

## How an agent uses a skill

Agents load skills in three stages, and each stage has a different budget.

| Stage | What loads | When | Budget |
| --- | --- | --- | --- |
| 1. Discovery | `name` and `description` of every skill | At the start of every session | About 100 tokens per skill |
| 2. Activation | The whole `SKILL.md` body | When a request matches the description | Under 500 lines, about 5,000 tokens |
| 3. Resources | Files in `references/`, `assets/`, `scripts/` | Only when the body tells the agent to load or run them | As needed |

Two things follow:

- **The description does all the work of stage 1.** If it does not say
  when the skill applies, the body is never read, however good it is.
- **Everything in the body costs context on every activation.** It sits
  beside the conversation, the code and other skills. A line the agent
  did not need makes the lines it did need easier to miss.

## 1. Decide whether a skill is the answer

A skill earns its place when an agent, without it, gets something wrong in
a way that repeats. Before writing one, check:

- **Does the agent actually fail?** Run the task without a skill first
  (step 7). If the agent already does it well, a skill only adds cost.
- **Can a script or a check enforce it instead?** A rule that a hook, a CI
  check or a lint rule can enforce does not belong in prose. Commit titles
  are enforced by `.githooks/commit-msg`, not by a skill.
- **Is it one coherent unit of work?** Too narrow, and several skills load
  for one task and may contradict each other. Too broad, and the
  description cannot say precisely when to use it. `write-commit` (stage
  and commit) and `pr-creator` (open a PR) are separate skills because each
  is useful alone; `branch-finishing` composes them.
- **Does an existing skill nearly cover it?** Run `find-skills` first.
  Extending a skill's description and body is cheaper than a new skill.

## 2. Start from real material

Skills written from general knowledge come out generic: "handle errors
appropriately", "follow best practices". The agent already knows those
things. What it lacks is *this project's* facts. Build the skill from:

- a real task you completed with an agent, noting where you corrected it;
- review comments and issues that keep recurring;
- `git log` of fixes in the area: what actually broke, and how;
- the repository's own conventions (`AGENTS.md`, ADRs, `docs/process/`).

For a skill adapted from another repository, the upstream skill is the
starting material, but replace its generic parts with Ingenious specifics
(paths, commands, issue format) and drop what does not apply.

## 3. Write the description

The description answers one question for the agent: *should I load this
now?* Ingenious descriptions follow one shape:

```yaml
description: Use when <situation or user intent>, <symptom> or <a nearby
  case the user would not name directly>. Triggers include "<phrase>",
  "<phrase>" and "<phrase>".
```

Guidelines:

- **Start with "Use when".** It frames the text as a decision rule, which
  is how the agent reads it.
- **Describe the user's intent, not the skill's mechanics.** "Use when a
  bug's root cause is not yet known" matches what the user is facing;
  "runs a hypothesis loop with instrumentation" does not.
- **Never summarise the workflow.** An agent that reads "classifies, then
  pins provenance, then writes" may act on that summary and skip the body.
- **Include cases that do not name the domain.** `systematic-debugging`
  lists "it's broken" and "it got slow", not only "debug this".
- **Mark the boundary** when a neighbour skill is close. `pr-heal` (CI
  failures *and* review comments in one pass) and `address-pr-comments`
  (review comments only) both handle PR feedback, so each description names
  the situation that is its own.
- **Be generous but stay under 1024 characters.** Under-triggering is the
  more common failure, but every description is loaded in every session.

Example from this repository:

```yaml
# Too vague: matches everything and nothing
description: Helps with branches.

# Ingenious form
description: Use when stale Git branches pile up on GitHub or locally and
  should be listed or removed, such as "clean up branches", "prune stale
  branches", "which branches can we delete" ...
```

## 4. Write the body

The specification sets no format. Ingenious bodies use these sections where
they fit, in this order:

1. **Purpose**: one or two sentences, and the core principle.
2. **When not to use it**: nearby requests that belong elsewhere.
3. **Workflow**: numbered steps, each saying how to tell it is done.
4. **Outputs**: files written, with paths.
5. **Gotchas** or **Red flags**: see below.
6. **Provenance**: for adapted skills only.

### Add what the agent lacks, cut what it knows

For each paragraph ask: *would the agent get this wrong without it?* If
not, delete it. The agent knows what Git is and how pull requests work. It
does not know that Ingenious branches are `<type>/<issue-number>`, that
`main` rejects direct pushes, or that commit titles must be `[#N]: subject`.

### Gotchas are the most valuable lines

A gotcha is a fact about this environment that defies a reasonable
assumption. They prevent the mistakes an agent will otherwise make every
time:

```markdown
## Gotchas

- A plain YAML value cut at ` #` loses the rest silently: quote any
  description that mentions `#N`.
- The `skills` CI job only runs when `.agents/skills/**`, `.claude/skills/**`,
  `AGENTS.md`, `NOTICE` or `scripts/check-skills.sh` changed.
```

Keep gotchas in `SKILL.md`, not in a reference file: the agent must read
them *before* it meets the situation. When you correct an agent while it
uses a skill, add the correction here.

### Match firmness to fragility

- Where several approaches are fine, give the goal and the reason, and let
  the agent choose. Explaining *why* lets it handle cases the rule did not
  foresee.
- Where one wrong step causes damage (deleting branches, publishing,
  rewriting history), be exact: the command, the order, and "do not add
  flags".
- Give a default, not a menu. "Use `gh api graphql` for review threads;
  fall back to `gh pr view --comments` if GraphQL is unavailable" beats a
  list of four equal options.

### Teach a method, not an answer

A skill should work for the next case, not just the one that prompted it.
"Read the issue's type with `gh issue view`, then map it to a branch
prefix" generalises; "use `feat/` for #42" does not. Specific facts
(paths, formats, limits) are fine inside a general method.

### Use templates for output

When output must have a fixed shape (a PR body, a handoff comment, a report
table), show the template. Agents match a concrete structure far more
reliably than a prose description of one. Short templates go inline; long
ones go in `assets/`.

### Use checklists and validation loops for long workflows

A checklist stops the agent skipping steps. A validation loop (do the work,
run a check, fix, repeat until it passes) stops it declaring victory early.
For risky batch operations, have the agent write a plan file, validate it,
and only then act.

## 5. Split large skills: progressive disclosure

When the body grows past about 300 lines, move material the agent does not
need on *every* run out of `SKILL.md`:

| Material | Goes in | Example |
| --- | --- | --- |
| Long reference (API notes, format specs, rubrics) | `references/` | `skill-reviewer/references/review-rubric.md` |
| Rarely used modes | `references/` | `issue-triage/references/sweep-mode.md` |
| Templates, schemas, data | `assets/` | a PR body template |
| Logic the agent would otherwise rewrite each time | `scripts/` | `pr-heal/scripts/fingerprint_ci_log.py` |

Link each file from `SKILL.md` with the condition for loading it:

```markdown
For a sweep of every untriaged issue, read
[references/sweep-mode.md](references/sweep-mode.md) instead of step 3.
```

"See references/ for details" gives the agent no reason to load anything.
Link files directly from `SKILL.md` (one level deep); a reference that
points to another reference may never be reached.

## 6. Bundle scripts carefully

Bundle a script when you see agents rebuild the same logic on every run, or
when a command is too fiddly to get right first time. An agent runs the
script and reads its output, so design for that reader:

- **No prompts.** Agents cannot answer interactive questions; a prompt
  hangs the run. Take input from flags, environment variables or stdin.
- **`--help` is the manual.** Description, flags, one example, and what
  each exit code means.
- **Errors say what to do.** "`--state` must be one of: open, closed.
  Received: all" lets the agent fix its call. "Invalid input" wastes a turn.
- **Structured output.** JSON on stdout for data; progress and warnings on
  stderr.
- **Safe by default.** Destructive or outward-facing actions get
  `--dry-run` and need an explicit flag to act. Make re-runs harmless.
- **Bounded output.** Agent tools truncate long output; summarise by
  default and offer `--limit` or `--offset`.
- **Standard library first** (Principle VIII). Tests go in
  `scripts/tests/`.

In `SKILL.md`, list the scripts and give the exact command, run through the
interpreter from the repository root:

```bash
python3 .agents/skills/pr-heal/scripts/read_ledger.py 123
```

## 7. Test it

Treat a skill like code: see it fail, then see it pass.

1. **Baseline.** Write 1–3 realistic scenarios and run each with a fresh
   agent that does not have the skill. Record what goes wrong. If nothing
   goes wrong, stop: the skill is not needed.
2. **Write the skill** against those failures.
3. **Trigger evals.** About 20 realistic queries: half should load the
   skill, half are near-misses that share its words but need something
   else ("update the README badge" for a skill about CI badges in PRs). Run
   each three times. Revise the description from 60% of the queries and
   judge it on the 40% held back, so it generalises rather than memorising
   the test phrases. Fix the concept, not the exact words of a failing
   query.
4. **Green.** Rerun the scenarios with the skill. When the agent still
   slips, it usually gives a reason; add that case to the body, a
   rationalisations table or the red flags, and rerun.
5. **Read the traces, not just the result.** An agent that tries three
   approaches before one works was given vague instructions; one that does
   irrelevant work was given instructions that do not apply.

Templates for `scenarios.md` and `results.md` are in
[`skill-creator/references/testing-skills.md`](../../.agents/skills/skill-creator/references/testing-skills.md).

## 8. Write for every agent

Ingenious skills must work for any agent that reads `AGENTS.md`
(Principle VI). When a step relies on a capability not every agent has
(subagents, parallel tool calls, a particular MCP server, a built-in
command), say what to do without it, next to that step. Name a specific
agent's behaviour only when it matters, and say that it is specific.

## 9. Adapting and vendoring

| Type | Meaning | What changes |
| --- | --- | --- |
| New | Written for Ingenious | Everything; no `NOTICE` entry |
| Adapted | Rewritten from an upstream skill | Body rewritten for Ingenious; upstream `LICENSE`, `NOTICE` entry and Provenance section |
| Vendored | Copied with minimal change | Only paths and missing cross-references; frontmatter fixed to pass the check |

Upstream skills often carry frontmatter keys the specification does not
define. Drop them or move them into `metadata`; they fail the check.
Pin the upstream commit SHA, never a branch, and check the licence before
copying anything.

## 10. Keep it alive

- When an agent misuses a skill, fix the skill in the same change as the
  fix it caused, and add a gotcha.
- When a skill stops triggering, rerun its trigger evals before rewriting
  the body.
- Retire a skill nobody triggers: remove its folder, symlink, `AGENTS.md`
  bullet and any `NOTICE` entry together.
- `skill-reviewer` audits an existing skill; `simplicity-review` looks for
  skills or sections that can go.

## Sources

The ideas here draw on the
[Agent Skills specification](https://agentskills.io/specification) and its
[skill-creation guides](https://github.com/agentskills/agentskills/tree/main/docs/skill-creation),
rewritten for Ingenious; no text is copied.
