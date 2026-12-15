# /check — run all local CI checks

Run the full local CI check suite.

Steps:
1. Run `scripts/check-all.sh` from the repository root.
2. If it passes: report "All checks passed."
3. If it fails: show the name of the failing check and the first error or failure line from its output.

Do not fix anything — just report what passed and what failed.
