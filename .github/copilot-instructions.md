# Ingenious Forge — GitHub Copilot instructions
# Mirrors the agent permission policy in docs/process/agent-permissions.md.

## Allowed without asking
- All git read commands (status, diff, log, show, branch, fetch)
- git add, commit (hooks in .githooks/ still apply)
- git push (non-forced only)
- git switch, checkout -b, worktree add/list
- All gh commands (gh pr, gh issue, gh project, gh workflow, gh run, etc.)
- npm install, npm ci, npm run, npx
- cargo add, cargo install
- curl, wget, all web fetches (unrestricted)
- node scripts/*, scripts/check-*.sh, scripts/test-hooks.sh
- .agents/skills/agent-sop/scripts/validate-sop.sh
- .agents/skills/skill-intake/scripts/check-skill.sh

## Always ask before
- git worktree remove
- git branch -d / -D (deletion)
- node scripts/sync-labels.mjs --apply
- gh workflow enable / gh workflow disable

## Never do
- Write to .github/workflows/** (CI trusted context — treat as high-risk)
- git push --force / -f / +refspec (any force push)
- git reset --hard origin/main
- git commit --no-verify / -n (hook bypass)
- git config core.hooksPath (hook path change)
- npm publish / npm dist-tag / npm unpublish
- gh repo edit / gh repo delete
- gh api with DELETE method
- rm -r / rm -rf (recursive delete)
- Read .env, *.pem, *.key, SSH/AWS credential files

## References
- Full policy: docs/process/agent-permissions.md
- Project guide: AGENTS.md
