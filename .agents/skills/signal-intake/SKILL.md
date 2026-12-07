---
name: signal-intake
description: Use when you have pasted external content — a LinkedIn post, article, announcement, release note, discussion, or any signal that might affect Ingenious's direction, process or build — and want to classify it, record it in the signal log, and optionally trigger a downstream action. Triggers include "process this", "log this signal", "capture this", "intake this article/post/announcement", "what should I do with this?", or any paste of external material with no other instruction.
license: Apache-2.0
compatibility: Requires the GitHub CLI (gh), git, curl and jq.
---

# Signal intake

Classify pasted external content into one of 13 actionable categories,
append a structured entry to the category's signal file under `docs/signal/`,
and offer downstream actions appropriate to the category.

Each entry records: date, source URL or description, category, one-paragraph
summary, and a "what this means for Ingenious" field. The signal files are
durable, searchable records of signals that informed the project, organised
by category so each file stays focused.

## When not to use it

- Creating a GitHub issue from scratch — use `issue-create`.
- Writing a decision record — use `decision-records`.
- Adding a project skill — use `skill-creator`.
- Reviewing a PR or responding to code review — use `change-review`.

## Inputs

| Input | Required | Description |
|---|---|---|
| Pasted content | Yes | The external text to classify and log |
| Source | No | URL or description ("LinkedIn post by X", "HN thread"); URLs in the pasted content are resolved automatically in step 1b |
| Date | No | Defaults to today (ISO 8601) |

## Workflow

### 1. Read and understand

Read the pasted content in full. Identify the main claim, development or
event it describes. Note who published it and when if stated.

### 1b. Resolve reference links

Extract every URL from the pasted content. Identify the primary reference —
the repo, article, release note or announcement the signal is actually about.
Follow all redirects (link shorteners such as `lnkd.in` or `bit.ly` must be
resolved to the final URL before logging — only the final destination URL is
logged; the shortener is discarded). Fetch the primary reference and note:

- the final resolved URL;
- any key facts the pasted text omitted: licence, version, benchmark
  methodology, caveats, breaking changes, API surface;
- whether the primary source contradicts or meaningfully extends the pasted
  summary.

**If the fetch fails** (paywall, dead link, bot block): log `[fetch failed]`
beside the URL in the Source field and proceed with the pasted text only.
Do not guess at details the pasted text did not state.

**If there are no URLs**: skip this step.

Fold the resolved details into the classification and summary so the log
entry reflects the primary source, not just the pasted snippet.

### 2. Classify

Assign the single best-fit category from the table below. When two
categories apply, pick the one with the more specific downstream action.

**Core — process and product routing**

| # | Category | Signal looks like |
|---|---|---|
| 1 | Product opportunity | A user need, gap or capability that Ingenious does not yet address |
| 2 | Build process improvement | A technique, tool or practice that could improve how Ingenious is built |
| 3 | Agent skill opportunity | An agent workflow, SOP or integration that could become a project skill |
| 4 | Team / agent process | A coordination, handoff, or working-agreement pattern |
| 5 | Strategic / roadmap signal | A market development, competitor move, or funding event affecting direction |

**Ingenious-specific — maps to PRD sections**

| # | Category | PRD anchor |
|---|---|---|
| 6 | Tool / platform update | §6.1 — provider adapters, integrations |
| 7 | Protocol / standard update | §6.1 — MCP, OpenAPI, WebSocket, git |
| 8 | Market / ecosystem signal | Positioning / non-goals (never surfaces in product docs — Principle VII) |
| 9 | Security / sandbox | §7 — OS sandbox on macOS/Linux/Windows |
| 10 | Platform capability | §7 — browser, OS, runtime capabilities |
| 11 | UX / interaction pattern | §6.2 — session view, workspace panel, approvals |
| 12 | Ecosystem / dependency | Stack: Node, Rust, React, Vite, Biome, Tailwind |
| 13 | Regulatory / compliance | §7 — all data on-device, opt-in telemetry |

### 3. Deep analysis

Before summarising, do the work that makes the log entry and the drafted
action accurate. Run these checks based on category:

**All categories:**

```bash
gh issue list --state open --limit 200 --json number,title,labels \
  | jq '.[] | {number, title}'
```

Scan for duplicate or related issues. If one exists, note its number — the
action in step 5 becomes "add a comment to #N" instead of a new issue.

**Category 1, 10, 11 (product / platform / UX):**
Read the relevant PRD section (`docs/PRD.md`) to understand the current
scope. Name the exact section that would change, or confirm the gap is
unaddressed.

**Category 2, 4 (build process / team process):**
Read the relevant `docs/process/` file to identify where the improvement
would slot in.

**Category 3 (agent skill opportunity):**
List `.agents/skills/` and check whether a skill with the same purpose
already exists. If one does, the action becomes "update `<name>`" not "add
new skill".

**Category 5 (strategic / roadmap):**
Read `docs/ROADMAP.md` to identify the nearest milestone or epic the signal
affects.

**Category 6, 7, 12 (tool / protocol / dependency):**
Identify the affected file(s) or crate(s) in the codebase — adapter, crate
name, `package.json` dependency — so the issue body is specific.

**Category 9, 13 (security / compliance):**
Read PRD §7 and note the specific constraint or sandbox requirement the
signal touches.

Record what you found. Use it in step 4 and to draft the action in step 5.

### 4. Summarise and log

Write:

- **Summary** (3–5 sentences): what the primary source actually says,
  stripped of hype, incorporating any facts from step 1b.
- **Analysis** (2–4 sentences): what step 3 found — the specific PRD gap,
  the existing skill or issue it touches, or why it is a no-op.
- **What this means for Ingenious** (1–2 sentences): the concrete next step,
  naming the exact thing to change or watch.

Determine the target file from the category slug table:

| Category | File |
|---|---|
| 1. Product opportunity | `docs/signal/product-opportunity.md` |
| 2. Build process improvement | `docs/signal/build-process-improvement.md` |
| 3. Agent skill opportunity | `docs/signal/agent-skill-opportunity.md` |
| 4. Team / agent process | `docs/signal/team-agent-process.md` |
| 5. Strategic / roadmap signal | `docs/signal/strategic-roadmap-signal.md` |
| 6. Tool / platform update | `docs/signal/tool-platform-update.md` |
| 7. Protocol / standard update | `docs/signal/protocol-standard-update.md` |
| 8. Market / ecosystem signal | `docs/signal/market-ecosystem-signal.md` |
| 9. Security / sandbox | `docs/signal/security-sandbox.md` |
| 10. Platform capability | `docs/signal/platform-capability.md` |
| 11. UX / interaction pattern | `docs/signal/ux-interaction-pattern.md` |
| 12. Ecosystem / dependency | `docs/signal/ecosystem-dependency.md` |
| 13. Regulatory / compliance | `docs/signal/regulatory-compliance.md` |

Ensure the target file exists (create with the header below if not).
Prepend a new entry:

```markdown
## <date> — <title or brief description>

**Source:** <resolved final URL or description>
**Category:** <number>. <category name>

### Summary

<3–5 sentence summary from primary source>

### Analysis

<2–4 sentences: PRD section, existing skill/issue, specific gap>

### What this means for Ingenious

<1–2 sentence next step>

---
```

The file header (created once per file, never repeated):

```markdown
# Signal log — <Category Name>

External signals classified as "<Category Name>" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---
```

After creating or updating a category file, update `docs/signal/README.md`
to list it if not already present (see the README format in the Outputs section).

### 5. Draft action and confirm

Using the analysis from step 3, draft the full output for the category's
action. Present it to the maintainer with a yes/no prompt.
**Do not execute until they say yes.**

| Category | Issue type | Action to draft and execute |
|---|---|---|
| 1 Product opportunity | `story` | Draft story issue body; run `issue-create` on approval. Also offer: "Run `/deep-research` on [resolved URL] to validate feasibility before filing?" |
| 2 Build process improvement | `chore` | Draft chore body linking the `docs/process/` file; run `issue-create` |
| 3 Agent skill opportunity | `chore` | If skill exists: draft update scope. If new: draft chore + pre-flight note for `skill-creator`; run `issue-create`. Also offer: "Run `/deep-research` on [resolved URL] to study the upstream implementation first?" |
| 4 Team / agent process | `chore` | Draft chore body linking `docs/process/working-agreements.md` or the relevant SOP; run `issue-create` |
| 5 Strategic / roadmap signal | `chore` or `epic` | Draft the trigger for `decision-records` or `roadmap-planning`; run on approval. Also offer: "Run `/deep-research` on [resolved URL] for a fuller competitive or strategic picture first?" |
| 6 Tool / platform update | `chore` | Draft chore naming the adapter or integration file; run `issue-create` |
| 7 Protocol / standard update | `chore` | Draft chore naming the protocol and affected crate; run `issue-create` |
| 8 Market / ecosystem signal | — | Log only — no issue (Principle VII) |
| 9 Security / sandbox | `bug` or `chore` | Draft issue naming the PRD §7 constraint; run `issue-create` |
| 10 Platform capability | `story` or `chore` | Draft issue body; run `issue-create` |
| 11 UX / interaction pattern | `story` | Treat as category 1; draft story issue body; run `issue-create` |
| 12 Ecosystem / dependency | `chore` | Draft chore naming the layer and package; run `issue-create` |
| 13 Regulatory / compliance | `chore` | Draft chore or ADR stub; run `issue-create` or `decision-records` on approval |

If a duplicate issue was found in step 3: show the existing issue number and
offer to add a comment instead of opening a new one.

### 6. Report

```
Logged: docs/signal/<category-slug>.md — <date> — <brief description>
Action: <issue #N created | #N commented | skill-creator pre-flight noted | decision-records triggered | log only>
```

## Red flags

- About to log a signal without reading the pasted content first.
- About to skip step 1b when a URL is present — the pasted snippet is the
  author's framing, not the source; always fetch the primary reference.
- About to log a shortener URL (`lnkd.in`, `bit.ly`, `t.co`) in the Source
  field — follow redirects until the final destination URL is reached; only
  that URL goes in the entry.
- About to skip step 3 — a summary without analysis produces vague issues.
- About to draft an issue body without checking for duplicates first.
- About to infer "what this means for Ingenious" from the category name alone
  (not the content or the analysis).
- About to state facts from the primary source as confirmed when the fetch
  failed — mark them as unverified.
- About to execute any action before the maintainer says yes (Principle IV).
- About to log a market/ecosystem signal (category 8) anywhere except
  `docs/signal/market-ecosystem-signal.md` — it must never appear in product
  docs (Principle VII).
- About to create more than one log entry per invocation.

## Outputs

- `docs/signal/<category-slug>.md`: one new entry prepended in the matching
  category file (created with a header if it does not yet exist).
- `docs/signal/README.md`: index listing all category files; updated when a
  new category file is created. Format:

  ```markdown
  # Signal log index

  Per-category signal files under `docs/signal/`. Entries are added by
  `/signal-intake`.

  | Category | File |
  |---|---|
  | 1. Product opportunity | [product-opportunity.md](product-opportunity.md) |
  | … | … |
  ```

- Optionally: a GitHub issue stub, an ADR stub, or a skill pre-flight note —
  only after maintainer approval.
