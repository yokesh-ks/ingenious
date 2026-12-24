---
name: frontend-design
description: Use when building a new screen, panel, component, dialog, empty state or flow in apps/web, or reshaping how an existing one looks or reads, before or while writing the TSX and Tailwind classes. Triggers include "design this screen", "build the UI for", "make this look right", "lay out the panel", "add an empty state", "redesign the composer", "what should this component look like", and turning a story with a UI acceptance criterion into components.
license: Apache-2.0
compatibility: Requires Node.js with npm (including Playwright via npx).

---

# Frontend design

Design and build `apps/web` UI so it belongs to the Ingenious design system
in `docs/design/`, not to the generic look an agent produces by default.
Ingenious is a working tool: people come to finish a task, so clarity,
density and consistent states matter more than expression. The design
system already made the big visual choices. This skill is about applying
them on purpose, planning before coding, and checking the result by looking
at it.

## When not to use it

- Reviewing existing UI code for accessibility or convention breaks: use
  `web-design-guidelines`.
- Changing the design system itself (tokens, colours, fonts, component
  rules in `docs/design/`): that is a design decision for the maintainer;
  record it with `decision-records`.
- Logic-only changes to hooks, stores or API clients with no visible
  output.
- Marketing pages, slides or anything outside `apps/web`: this skill
  assumes the Ingenious design system and product screen.

## Workflow

### 1. Load the system

Read before planning, every time:

- `docs/design/README.md`: the four rules, copy rules and verbs, colour,
  type, layout, edges, motion, states and the Ingenious screen layout.
- `docs/design/shadcn.md`: how Shadcn components take the theme, and where
  the two systems disagree.
- `docs/design/tokens.css` and `apps/web/src/styles/globals.css`: the
  token names you may use.
- `docs/design/components/<Name>/README.md` (and `preview.html`) for every
  component the screen will include.
- ADR 0035 in `docs/decisions/` (React, shadcn/ui and TanStack), and
  ADRs 0002, 0009, 0010 and 0013 for the ideas it brings back.

If the story or user gives a visual direction, it wins over your habits,
but not over the design system. If the two conflict, stop and ask.

### 2. Write a short design plan

Before any TSX, write the plan to
`output/scratchpad/<project>/design-<slug>.md` (Git-ignored). It is
required even for one small component: a small surface takes a short plan,
not no plan. The final report quotes it (see "Report"). It covers:

- **Job:** who uses this surface and the one task it serves.
- **Content:** the real data it shows, with realistic values, and every
  state: loading, empty, error, held, disabled, long content, narrow
  width.
- **Structure:** an ASCII wireframe placing it in the four-column layout
  (rail, sidebar, conversation, workspace panel), with alignment.
- **Parts:** which existing `components/ui/` primitives and design-system
  components it reuses, and anything genuinely new.
- **Tokens:** the colour, type, spacing and radius tokens each part takes.
  Every colour must report a fact (rule 1); name the fact.
- **Copy:** labels, buttons, empty and error text, using the verb table.
- **Spec match:** where a design-system component already specifies this
  surface, its props, ARIA role, colours and copy pattern. Follow the spec;
  list any deliberate departure with the reason.

### 3. Check the plan against the brief

Read the plan back against the story and the design system and revise
anything that is a default rather than a choice. Common defaults to catch:

- identical cards as the page structure, or cards inside cards;
- a coloured accent with no status behind it;
- uppercase eyebrow labels above headings (only `punch` cells are capitals);
- monospace for anything that is not a record (figures, hashes, times,
  command output);
- a modal for a task that needs no interruption;
- a spinner for something that is not `running`;
- section numbers when the content is not a sequence;
- entrance animation on every item.

Say what you changed and why. Only then write code.

### 4. Build

- Reuse before adding: `components/ui/` primitives, then existing feature
  components, then a new component in `src/features/<domain>/components/`
  (ADR 0009). Do not edit CLI-owned files in `components/ui/` by hand.
- Style with Tailwind utilities mapped to the tokens. No raw hex values, no
  palette classes such as `bg-blue-500`, no inline `style=` except for
  truly dynamic values.
- Build every state from the plan, with real copy, not placeholders.
- Meet the floor without announcing it: visible 2px `focus` ring on every
  focusable element, labels on inputs and icon buttons, keyboard access,
  4.5:1 text contrast, `prefers-reduced-motion` respected, layout that
  holds at the panel's narrowest width.
- Write the component's tests in its `__tests__/` folder: the states and
  the interactions, not the markup.

### 5. Look at it

Run the app or a preview and look at the result in both light and dark
themes, at the widths it ships at. The `webapp-testing` skill's
`scripts/snapshot.mjs` takes those screenshots with the Playwright already
in `apps/web`; open the images it saves. If nothing can render the page, this step is not skipped: put "Not checked
rendered" in the first lines of your report and give the user a short
checklist of exactly what to look at (theme, width, state, element). Tests
passing is not a substitute: they do not see colour, contrast or overflow.
Check in one pass:

- hierarchy: is the one task obvious within a few seconds?
- spacing on the 4px scale, aligned to neighbouring columns;
- each state from the plan, including empty and error;
- long names, long paths and large numbers do not overflow;
- the copy follows the content rules (sentence case, verbs, counts, no
  exclamation marks).

Fix what one look shows before looking again. Then remove one thing that
does not serve the task.

### 6. Hand off

These three steps are part of this skill, not follow-ups for someone else.

1. Run the web checks:

   ```bash
   cd apps/web && npm run lint && npm run format:check && npm run typecheck && npm test && npm run build
   ```

2. Review each changed `.tsx` file against this list, line by line, and
   write one result per item in the report (pass, or `file:line` and the
   fix):
   - no raw hex, no palette classes (`bg-red-500`), no inline `style=`
     except dynamic values;
   - every icon-only button and input has an accessible name;
   - every focusable element keeps the visible focus ring;
   - the ARIA role matches the design-system spec, and status is never
     shown by colour alone;
   - text can wrap or truncate with a title at the narrowest width;
   - no file in `components/ui/` was edited by hand;
   - host data comes through TanStack Query hooks and every table uses
     the shared data table in `components/data-table/`.

   For a full audit against the live Web Interface Guidelines as well, run
   the `web-design-guidelines` skill; it is recommended, not required.
3. Follow `verify-before-done` before saying the work is done.

### Report

End with this report, every heading filled. A heading you cannot fill
says "Not done" and why; it is never left out.

```markdown
**Design plan:** <path to the plan>, plus its job, states and spec match in 3–5 lines.
**Rendered check:** <what you looked at, in which themes and widths> | Not checked rendered: <checklist for the user>
**Checks:** <lint (Oxlint), format check (Biome), type check, test and build commands with their result lines>
**Hand-off review:** <one line per step-6 item: pass, or file:line and fix>
**Files:** <each file added or changed>
**Departures from the design system:** <each one with the reason, or "None">
```

## Outputs

- Components under `apps/web/src/features/<domain>/components/` with tests
  in the sibling `__tests__/` folder.
- Design plan in `output/scratchpad/<project>/design-<slug>.md`
  (Git-ignored).
- The report above, as the final message.

## Red flags

- Writing TSX before reading `docs/design/README.md` in this session.
- A colour, icon or animation you cannot tie to a fact or an action.
- `proof` used for anything a check did not confirm, or for diffs (use
  `added` and `removed`).
- Only the happy path built; empty, error and held states missing.
- Saying the UI is done without having looked at it rendered, or without
  the "Not checked rendered" line and checklist when you could not.
- Reporting back without the step-6 hand-off review, one line per item.
- Writing TSX with no design plan file, because "it is only a small
  component".
- Choosing an ARIA role, colour or prop set different from the
  design-system component spec without listing it as a departure.
- Changing a token or design-system rule to make one screen easier.

| Excuse | Reality |
| --- | --- |
| "Too small for a plan." | The plan for a small surface is ten lines; skipping it is how the spec gets missed. |
| "The reviewer will catch it." | The hand-off review is this skill's last step; leaving it out sends known breaks to review. |
| "Tests pass, so it looks fine." | Tests do not see colour, contrast or overflow. |

## Provenance

Written for Ingenious. The plan, self-review and look-before-done passes
borrow ideas, not text, from the `frontend-design` skill in
https://github.com/anthropics/skills and the Operate mode and craft floor
of https://github.com/pbakaus/impeccable (both Apache License 2.0).
