# Onboarding and playbooks

How Ingenious gets a new user productive (PRD 2.0, epic #419). Each part is
documented here as it lands.

## First-run checklist (#608)

The home page (`/`) shows a **Getting started** checklist with four items:
add a model provider, open a project, start a chat and start a session in
a project. Each item ticks by itself as it happens; the page reads
`GET /api/onboarding/checklist` every 10 seconds while the checklist shows.
An item that isn't done links to where it is done.

The host works the items out from what exists: a provider counts once the
model catalogue has a default model, and chats and sessions count even if
archived. The checklist goes away once every item is done, or when the user
presses **Hide checklist**, which this device remembers
(`ingenious.checklist-dismissed`). It sits above the first-run guide, which
can be put away on its own.

## Provider setup in the first run (#609)

The first-run guide's **Add a model provider** step offers each built-in
provider with **Connect**, which opens the key form. Saving a key makes a
real test call at once (`POST /api/settings/providers/{id}/key/test`) and
shows whether the provider answered, with its error when it didn't.

The guide also looks for a local runtime (`GET /api/settings/ollama`).
When Ollama answers and has at least one model, the step counts as done
without a key and says how many models it found. When Ollama isn't running,
or has no models, the step says so with a **Check** button that looks
again. The checklist's provider item refreshes Ollama before it reads the
model catalogue, so a runtime started later ticks it too.

## Playbook format (#610)

A playbook is a Markdown file that the agent runs step by step. It opens
with front matter between `---` lines, then an optional overview, then one
`## ` heading per step. The text under a step's heading is the prompt the
agent runs for that step.

```markdown
---
name: bug-fix-loop
title: Bug Fix Loop
description: Reproduce a bug, fix it, test it and open a pull request.
version: 1
tags: code, git
---

# Bug Fix Loop

What the playbook is for, shown before it runs.

## Reproduce the bug
Write the smallest test that shows the bug.

## Open a pull request [risky]
Push the branch and open a pull request.
```

| Key | Required | Meaning |
| --- | --- | --- |
| `name` | yes | Lowercase letters, digits and single hyphens, at most 64 characters. It names the file (`<name>.md`) and is unique in a gallery. |
| `description` | yes | One line on what the playbook does. |
| `title` | no | The name people see. Defaults to `name`. |
| `version` | no | A whole number above 0. Defaults to 1. |
| `tags` | no | Comma-separated words for search, stored in lowercase. |

Other keys, or a key given twice, are errors.

Steps:

- A playbook has between 1 and 50 steps.
- A step's title is its heading text. Titles must be unique, ignoring case.
- A step needs a prompt: some text under its heading.
- A heading that ends in `[risky]` marks a step that needs the user's
  approval before it runs, such as pushing or opening a pull request.
- A `# ` title line before the first step is skipped. `## ` lines inside a
  fenced code block belong to the step's prompt.

The validator is `agent::playbooks::parse`. It returns the playbook or every
problem, each with its line (0 means the file as a whole). The server
offers it as `POST /api/playbooks/validate` with `{ "text": "…" }`, which
answers `{ "playbook": …, "problems": [ { "line", "message" } ] }`.
`GET /api/playbooks/bundled` lists the playbooks Ingenious ships with, kept
in `server/crates/agent/playbooks/`: `morning-triage`, `bug-fix-loop` and
`release-notes`. A test checks that each of them validates.

## Running a playbook (#611)

The Playbooks page (`/playbooks`, linked from the empty main view) starts a
bundled playbook in a repository and lists every run. A run opens one
project session titled "Playbook: <title>" and sends each step's prompt in
order. The first step's prompt carries the playbook's overview. The next
step is sent only after the agent's turn for the current one ends.

| Run status | Meaning |
| --- | --- |
| `running` | A step is running. |
| `waiting` | The current step is marked `[risky]`. It runs only after **Approve and run**, or **Skip step** moves past it. |
| `paused` | The user stopped the run, or its turn was interrupted. |
| `failed` | A step's turn ended with an error. The error is shown on the run. |
| `done` | Every step ran or was skipped. |

Each step shows `pending`, `waiting`, `running`, `done`, `skipped` or
`failed`.

**Resume** runs the current step again. It is offered for a stopped or
failed run, and for a run still marked running whose session is not running,
such as after the server restarted. A risky step asks for approval again on
resume, since the earlier approval was for a try that did not finish.

The server routes are `GET/POST /api/playbooks/runs`,
`GET /api/playbooks/runs/{id}`, and `POST` on `/approve`, `/skip`, `/stop`
and `/resume` under a run. A run starts from a bundled playbook's `name` or
from a playbook file's `text`. Runs are kept in the `playbook_runs` table.

## The playbook gallery (#612)

The Playbooks page opens with a gallery of every playbook that can run:
the bundled ones, then those of installed packages that are switched on
with every permission granted. Each card shows the title, description,
where it came from (Bundled or the package's name), how many steps it has,
how many need approval, and its tags. **Run** asks for a repository and
starts it.

The search box keeps the playbooks whose title, name, description, tags or
package name hold every word typed, ignoring case.

A package adds playbooks with the `playbook` capability: each Markdown
entry point in its manifest (`entrypoints`) is read as a playbook file. A
file that is not a valid playbook, or that a link leads out of the package
folder, is left out. `ingenious init <name> --type playbook` scaffolds a
`PLAYBOOK.md` that is valid as it is, with one ordinary step and one risky
step to edit.

`GET /api/playbooks` returns the gallery as
`[{ "playbook", "package_id", "package_name" }]`. To run a package's
playbook, `POST /api/playbooks/runs` takes its `name` and `package_id`.

## The sample project (#613)

When no repository is open yet, the first-run checklist offers **Make a
sample project**. The user types or chooses a folder, and Ingenious makes a
new `ingenious-sample` folder inside it (`ingenious-sample-2` and on when
the name is taken), then opens it as a project.

The sample is a tiny Python to-do list with one bug on purpose and a test
that shows it, plus a README that suggests what to try: a chat about the
code, a session that fixes the failing test, and the Bug Fix Loop playbook.
Its first commit is made as "Ingenious", whatever git identity the user has
set up. The template lives in `server/ingenious-server/sample/`.

A `.ingenious-sample` file marks the folder. While the sample exists, the
checklist and the empty main view show **Open** and **Delete**. Delete
forgets the project and its sessions and removes the folder. The server
refuses to delete a folder that has no marker, so no other project can be
deleted this way.

Routes: `GET /api/onboarding/sample-project` (the sample, or `null`),
`POST /api/onboarding/sample-project` with `{ "parent" }` (an absolute
folder path), and `DELETE /api/onboarding/sample-project/{id}`.
