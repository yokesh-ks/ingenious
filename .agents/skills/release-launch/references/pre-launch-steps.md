# Pre-launch steps 3a–3h

The detail behind step 3 of `release-launch`. Record each item's result in
`output/planning/release-v${VERSION}/pre-launch-checklist.md`
(from [pre-launch-checklist.md](pre-launch-checklist.md)).

## 3a. Binaries built

Confirm that a binary exists for each PRD §8 target:

| Target | Path pattern |
| --- | --- |
| macOS arm64 | `dist/ingenious-macos-arm64` |
| macOS x64 | `dist/ingenious-macos-x64` |
| Linux x64 | `dist/ingenious-linux-x64` |
| Linux arm64 | `dist/ingenious-linux-arm64` |
| Windows x64 | `dist/ingenious-win-x64.exe` |

```bash
ls -lh dist/ingenious-*
```

All five must exist and be non-zero.

## 3b. Launcher selects the right binary

Read the `bin` entry in `package.json` and confirm the launcher script
selects the correct platform binary on each OS. A manual trace or a unit
test output suffices; record what was checked.

Note (PRD R1): WSL users run the Linux binary; the launcher must not
attempt the Windows binary inside WSL.

## 3c. Smoke test from the packed tarball

```bash
npm pack
TARBALL=$(ls ingenious-*.tgz | tail -1)
npx "./$TARBALL"
```

The test passes when, on at least one OS:
- the server starts (no crash within 10 s);
- the browser opens to `http://localhost:<port>`;
- a prompt edits a file and the edit appears in the working directory.

This is the PRD §9 Phase 0 exit criterion. Record the OS and result.

## 3d. localhost-only binding

Confirm the server binds to `127.0.0.1` (or `::1`) only, not `0.0.0.0`.
Check the server source or the output of:

```bash
npx "./$TARBALL" &
sleep 3
ss -tlnp 2>/dev/null | grep <port> || netstat -an | grep <port>
kill %1
```

This is PRD R3.

## 3e. Package contents — no secrets

```bash
npm pack --dry-run 2>&1 | grep -E "^npm notice"
```

Review the file list. Confirm:
- No `.env`, `*.pem`, `id_rsa`, `*.key`, or credential files.
- No `node_modules/` unless intentional and size-approved.
- Binary files for all five targets are present.
- `LICENSE` and `NOTICE` are in the package root.

## 3f. Third-party licences

Confirm that the licences of all bundled npm dependencies have been
reviewed and are compatible with Apache 2.0. A generated SBOM or the
output of `npx license-checker --summary` is sufficient evidence.

## 3g. Release notes

Write the release notes from the merged PRs since the last tag:

```bash
LAST_TAG_DATE=$(git log -1 --format=%aI "$LAST_TAG" 2>/dev/null || echo "1970-01-01T00:00:00Z")
gh pr list --state merged --base main \
  --search "merged:>${LAST_TAG_DATE}" \
  --json number,title,mergedAt | jq -r '.[] | "- #\(.number) \(.title)"'
```

The notes must:
- Group changes by type (`feat`, `fix`, `docs`, …).
- Include a **Breaking changes** section if any `!` or `BREAKING CHANGE`
  commits are present.
- Contain no AI attribution.

Save to `output/planning/release-v${VERSION}/RELEASE_NOTES.md`.

## 3h. Time to first response

Verify (or estimate from timing the smoke test) that a new user running
`npx ingenious` for the first time reaches an agent response within
5 minutes (PRD §10). Record the measured or estimated time.
