# Pull request template

Use this template for the pull request body when finishing a branch with
the "Push and open a PR" option. Fill in each section; do not remove
headings. The same sections appear in `.github/pull_request_template.md`
so human PRs follow the same format.

---

## Summary

<!-- Lead with an imperative verb: what the change does and why it was needed.
     - Sentence 1: what changed ("Replace X with Y", "Fix a crash when …").
     - Sentence 2: why this was needed / what problem it solves.
     - Sentence 3 (optional): a trade-off, limitation or follow-up.
     Do not restate the file list or diff — that belongs in Changes.
     See references/how-to-write-better-pull-request-summaries.md for examples. -->

## Linked issue

<!-- Closes #N for the issue this PR implements.
     Refs #N for related issues not closed by this PR.
     A PR with the chore label and a chore: or docs: title may omit this. -->

## Changes

<!-- Bullet list of what changed, grouped by area. -->

## Verification

<!-- Automated checks (from verify-before-done):
     - <command> → exit <code>, <counts or key line>
     - Baseline: <new failures / pre-existing failures / no baseline>
     - Acceptance: [x] AC1 (<evidence>) [ ] AC2 (not met: <reason>)
     - Not verified: <what and why, or "nothing">

     Manual testing (if applicable):
     - Steps to reproduce or exercise the change.
     - Expected output / UI state that confirms it works. -->

## Review

<!-- Paste the summary from change-review:
     findings count, severity breakdown, and resolution status. -->

## Notes

<!-- Anything the reviewer should know, or "None."
     Include screenshots, Postman captures, or other visual evidence
     for UI or API changes. -->
