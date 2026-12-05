# PR Gate Report Template

Use this template verbatim. Replace every `<placeholder>` with real values.
Never omit a section. Never print placeholder text in a final report.

---

```
╔══════════════════════════════════════════════════════╗
║  PR Gate Report — <ISO-8601 timestamp>               ║
╚══════════════════════════════════════════════════════╝

Branch : <branch-name>
Base   : <base-commit-sha> (<origin/main or merge-base>)

STACK DETECTED
  Languages    : <e.g. TypeScript, Rust>
  Package mgr  : <npm | pnpm | yarn | cargo | n/a>
  Monorepo     : <yes — affected packages: X, Y | no>

FILES CHANGED  (<N> total)
  <file-1>
  <file-2>
  … <N-2> more                   ← only when N > 20

CHECKS RUN
  ┌──────────────────────────────┬──────────┬──────────┐
  │ Check                        │ Status   │ Duration │
  ├──────────────────────────────┼──────────┼──────────┤
  │ repo hygiene (check-all.sh)  │ ✓ pass   │ 3.2s     │
  │ web build                    │ ✗ FAIL   │ 12.1s    │
  │ web lint/format              │ ✓ pass   │ 2.8s     │
  │ web tests                    │ skipped  │ —        │
  │ rust build                   │ ✓ pass   │ 8.4s     │
  │ rust clippy                  │ ✓ pass   │ 4.1s     │
  │ rust fmt                     │ ✓ pass   │ 0.9s     │
  │ rust tests                   │ ✓ pass   │ 11.2s    │
  └──────────────────────────────┴──────────┴──────────┘

  Skipped reason: web tests — <reason, e.g. "no test files in affected paths">

FAILURES

  [NEW] web build
  Command : cd apps/web && npm run build
  Error   : src/features/chat/components/MessageList.tsx(42,7):
              Type 'string' is not assignable to type 'number'.
  Fix     : Changed prop type to `string` in MessageList.tsx line 42.
  Status  : ✓ Fixed — revalidation exit 0

  [PRE-EXISTING] rust clippy warning
  Command : cd server && cargo clippy --workspace --all-targets
  Warning : server/src/main.rs:17: unused variable `cfg`
  Note    : Present on main before this change. Not fixed in this PR.

ESCALATION NEEDED
  (none)   ← or list items that cannot be auto-fixed

──────────────────────────────────────────────────────
  VERDICT: READY
──────────────────────────────────────────────────────

  Local checks passed. GitHub CI must still pass before
  this PR can merge.
```

---

## Verdict values

| Verdict | Meaning |
|---|---|
| `READY` | All new checks green; no new failures remain. |
| `BLOCKED` | One or more new failures remain unfixed. List them. |
| `ESCALATION` | One or more failures cannot be auto-fixed. List them and what decision or action is needed. |

## Notes on the template

- Keep the box width at 56 characters inside the borders.
- The `ESCALATION NEEDED` section is always present; write `(none)` when empty.
- Do not truncate error output in the `FAILURES` block — include enough
  context for a reviewer to understand the issue without re-running.
- The reminder line at the bottom is mandatory in every report, regardless
  of verdict.
