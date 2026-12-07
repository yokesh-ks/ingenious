---
name: simplicity-review
description: Use when a diff, branch, PR or the whole repository should be checked for over-engineering or for Principle VIII (Simplicity first). Triggers include "is this over-engineered", "what can we delete", "review for bloat", "simplicity check", "Principle VIII check", "do we need this dependency", "find dead code", a new dependency or crate added to package.json or Cargo.toml, and a new abstraction with only one user.
license: MIT
compatibility: Requires git and the GitHub CLI (gh).
---

# Simplicity review

A review that looks only for what can be removed: code, dependencies,
abstractions and config that no current requirement needs. Its best outcome
is a shorter diff. It applies Principle VIII of `AGENTS.md`, which says a
change must not add a language, service, datastore or runtime dependency
beyond `docs/PRD.md` §8 without a recorded reason, and should not add code,
config or docs that no current PRD requirement uses.

It lists findings and applies nothing. Fixes happen only when the user picks
them.

## When not to use it

- Correctness, security or performance review: use `change-review`. This
  skill deliberately ignores bugs so its findings stay short and specific.
- UI quality and accessibility: use `web-design-guidelines`.
- Planning documents: use `plan-analysis`.
- Reviewing a skill's wording: use `skill-reviewer`.

## Workflow

### 1. Pick the scope

- **Diff mode** (default): the current branch against its base,
  `git diff origin/main...HEAD`, or a PR named by the user
  (`gh pr diff <N>`).
- **Audit mode**: the whole repository or a folder the user names, such as
  `apps/web/src/features/chat/`. Skip `node_modules/`, `dist/`, `target/`,
  generated files such as `apps/web/src/api/types.ts`, vendored code under
  `vendor/` and `components/ui/` (owned by the Shadcn CLI, ADR 0010).

### 2. Check dependencies first

New dependencies are the most expensive kind of complexity, so start there.

```bash
git diff origin/main...HEAD -- '*package.json' '*Cargo.toml'
```

For each added runtime dependency, language, service or datastore:

- Is it named in `docs/PRD.md` §8, or does the plan or an ADR in
  `docs/decisions/` record the simpler option and why it falls short? If
  neither, it is a Principle VIII finding.
- Does the standard library, the platform (browser, Node, Rust std) or an
  installed dependency already do it?

### 3. Hunt

Read the changed code (or the audit scope) and look for:

- code, flags or config nothing reads; options nobody sets;
- an interface, trait or factory with one implementation or one caller;
- a wrapper that only passes calls through;
- hand-written code for something the standard library or platform ships
  (`Intl`, `URL`, `structuredClone`, CSS instead of JS, `std::fs`, `serde`
  already in the workspace);
- a helper that duplicates one already in `apps/web/src/lib/` or
  `server/crates/utils/`;
- scaffolding "for later": empty modules, unused exports, TODO layers;
- docs or config that no current PRD requirement uses.

Before calling something unused, `grep` for its callers. A finding you did
not check wastes the reader's time.

### 4. Report

One line per finding, biggest cut first:

```text
<file>:L<line>: <tag> <what to cut>. <what replaces it>.
```

`<line>` is the line in the changed source file, not in the diff or patch
text. When reading a diff, count from the `+<start>` of the hunk header
(`@@ -a,b +start,n @@`). A reader who opens the file at a diff-file line
number lands in the wrong place.

| Tag | Meaning | Replacement |
| --- | --- | --- |
| `delete:` | Dead code, unused option, speculative feature. | Nothing. |
| `stdlib:` | Hand-written version of a standard library feature. | Name the function. |
| `native:` | Dependency or code doing what the platform already does. | Name the feature. |
| `yagni:` | Abstraction with one implementation, layer with one caller. | Inline it until a second user exists. |
| `shrink:` | Same logic, fewer lines. | Show the shorter form. |
| `viii:` | Dependency, service or datastore outside PRD §8 with no recorded reason. | Remove it, or record the reason with `decision-records`. |

Examples:

```text
apps/web/src/lib/format.ts:L12-38: stdlib: 27-line date formatter. Intl.DateTimeFormat, 1 line.
server/crates/services/src/store.rs:L40: yagni: SessionStore trait with one impl. Use the struct directly.
apps/web/package.json:L31: viii: new runtime dep "lodash" for one debounce call. 8-line local debounce, or record why not.
```

End with `net: -<N> lines, -<M> dependencies possible.` If there is nothing
to cut, say `Lean already.` and stop.

### 5. Hand off

Ask which findings to apply. Apply only those, then run the checks for the
touched package (`scripts/check-web.sh` or `scripts/check-server.sh`) and
`verify-before-done` before saying the change is done.

## What not to flag

Never suggest removing:

- input validation at a trust boundary (API handlers, sandbox, file paths);
- error handling that prevents data loss or a hung session;
- security controls, the sandbox, secret encryption (ADR 0006, 0008);
- accessibility basics: labels, focus states, keyboard handling;
- one small test that guards non-trivial logic;
- anything the user or the story's acceptance criteria asked for.

If the user wants the fuller version after hearing the finding, it stays.

## Red flags

- A finding with no line reference or no replacement: rewrite or drop it.
- A line number taken from a `.diff` or `.patch` file rather than the
  source file it changes.
- Calling code unused without having searched for callers.
- Drifting into bug or style comments: move them to `change-review`.
- Editing files before the user picked findings.

## Provenance

Adapted from `ponytail-review` and `ponytail-audit` in
https://github.com/StarQuant/ponytail-skill, paths
`skills/ponytail-review/` and `skills/ponytail-audit/`, commit
`14a0d79548d4de8fc2de95c1b94bb0de63a739d3`, MIT License, Copyright (c) 2026
DietrichGebert. See `LICENSE`. Ingenious kept the one-line finding format,
the tags and the net-lines total. It added the `viii:` tag and the PRD §8
dependency check, merged the diff and repository modes into one skill, and
dropped the always-on persona, intensity levels and plugin commands.
