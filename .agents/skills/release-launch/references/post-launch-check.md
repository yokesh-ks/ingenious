# Post-launch check

The detail behind step 6 of `release-launch`. Run it within 48 hours of
promoting to `latest`; `${VERSION}` is the confirmed release version.

Record
results in `output/planning/release-v${VERSION}/post-launch.md`.

1. **Fresh install.** Run `npx ingenious@latest` on a clean machine
   or container (no prior install). Confirm the smoke test from step 3c
   still passes.

2. **New issues.** Check for issues opened after the release:

   ```bash
   SINCE=$(date -u -v-48H +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || \
           date -u --date '48 hours ago' +%Y-%m-%dT%H:%M:%SZ)
   gh issue list --state open \
     --search "created:>${SINCE}" \
     --json number,title,labels
   ```

   Triage any `bug` or `P0`/`P1` issues. If a critical bug is found,
   move to the rollback plan (step 7).

3. **npm download count** (optional, informational):

   ```bash
   npm info ingenious --json | jq '.dist-tags, .time["${VERSION}"]'
   ```
