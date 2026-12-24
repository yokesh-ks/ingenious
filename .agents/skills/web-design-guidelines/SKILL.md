---
name: web-design-guidelines
description: "Use when reviewing web UI code for design quality, accessibility, layout correctness, or Ingenious stack conventions. Triggers: review my UI, check accessibility, audit design, review UX, check my component, does this follow our design conventions, review the web SPA, check against best practices."
license: MIT
compatibility: Requires curl and Node.js with npm.
---

# Web design guidelines

Reviews `apps/web/src/` files against two rule sets:

1. **Vercel Web Interface Guidelines** — fetched live before each review so the
   rules are always current.
2. **Ingenious stack conventions** — Tailwind CSS, Shadcn UI, TanStack, Oxlint and Biome, and the
   component structure from ADRs 0002, 0009, 0010 and 0013.

Reports findings in `file:line — issue` format, ordered by severity.

## When not to use it

- Reviewing Rust server code — use `change-review`.
- Reviewing skill files — use `skill-reviewer`.
- Reviewing logic bugs or correctness — use `change-review`.

## Workflow

### Step 1 — Identify files

If the user named a file or pattern, use it.
If not, ask: "Which file or pattern should I review? (e.g. `src/features/chat/`)"

Default scope when reviewing broadly: `apps/web/src/`.

### Step 2 — Fetch Vercel guidelines

Fetch the live rule set before reading any files:

```
https://raw.githubusercontent.com/vercel-labs/web-interface-guidelines/main/command.md
```

If the fetch fails, note it and proceed with the Ingenious conventions only.
Do not apply stale cached rules.

### Step 3 — Read target files

Read the named files. For large directories, focus on component files
(`.tsx`, `.css`) rather than generated or vendored files.

### Step 4 — Apply both rule sets

**Vercel guidelines:** apply every rule from the fetched `command.md`.
Follow the output format it specifies.

**Ingenious conventions** (always apply, regardless of fetch result):

| Convention | Rule |
|---|---|
| Tailwind CSS | No inline `style=` props except for truly dynamic values; utility classes preferred; no custom CSS that duplicates a Tailwind utility |
| Shadcn UI | CLI-managed primitives live in `components/ui/`; hand-copied AI elements live in `components/ai-elements/`; do not move or rename either layer (ADR 0035) |
| Lint and format | No code that would fail `npm run lint` (Oxlint) or `npm run format:check` (Biome); no suppression comments without a reason |
| TanStack | Host data through TanStack Query hooks, never `fetch` in a component; routes in `src/routes/` (TanStack Router); every table uses `components/data-table/` on TanStack Table; long lists use TanStack Virtual |
| Feature structure | Domain code lives under `src/features/<domain>/`; only genuinely cross-cutting code belongs in the top-level shared layers (ADR 0035) |
| Markdown renderer | Shared Markdown rendering uses the component in `components/markdown/`; do not duplicate it inline |
| Accessibility | Interactive elements have accessible names; colour contrast meets WCAG AA; keyboard navigation is not broken |

### Step 5 — Report findings

```
file:line — [vercel | ingenious] severity: description
```

Severity levels: `error` (must fix), `warning` (should fix), `info` (consider).

Group by file. If no issues are found, say so explicitly.

## Agent portability

This skill uses web fetch for the live guidelines. If your agent lacks web
fetch: skip step 2, apply the Ingenious conventions only, and note that the
Vercel guidelines could not be fetched.

## Provenance

Adapted from the `web-design-guidelines` skill in
https://github.com/bytedance/deer-flow, path
`skills/public/web-design-guidelines/`, commit
`5888a5ba16276e3ccbaf318cad9d520c5585208a`, MIT License,
Copyright (c) 2025 Bytedance Ltd. and/or its affiliates;
Copyright (c) 2025–2026 DeerFlow Authors. See `LICENSE`.
Ingenious kept the live-fetch approach for Vercel guidelines and the
`file:line` output format; added the Ingenious stack conventions table
(Tailwind, Shadcn UI, Biome, feature structure, Markdown renderer,
accessibility) and the two-rule-set workflow.
