#!/bin/sh
# Check that tracked files do not contain the old product name
# (case-insensitive, word-boundary match for "forge"). Stops it from
# creeping back after the rename (#300, Epic #287). POSIX sh. CI job: names.
#
# Usage: scripts/check-names.sh
#
# Allowlisted paths (never checked):
#   docs/reference/      — generated reference docs for studied projects
#   docs/decisions/      — ADRs (historical record, not rewritten)
#   docs/retrospectives/ — retrospective documents
#   */LICENSE            — vendored licence files
#   .github/prd-banned-names.txt — the banned-names list itself
#   packages/launcher/bin/ — pre-built binaries and bundled web assets
#   Cargo.lock files     — auto-generated lock files
#
# Allowlisted content patterns (skipped even inside checked files):
#   forge.db / forge.db-wal / forge.db-shm — legacy database migration
#     code and its tests (issue #297); the old filename must stay as a
#     string literal so the migration can rename the file.
#   yokesh-ks/ingenious-forge — the old repository URL, still present in
#     provenance notes and historical comments until the repo is renamed.

root=$(cd "$(dirname "$0")/.." && pwd)

# Collect checked files: all tracked text files outside the allowlisted paths.
files=$(git -C "$root" ls-files \
  -- \
  ':(exclude)docs/reference/' \
  ':(exclude)docs/decisions/' \
  ':(exclude)docs/retrospectives/' \
  ':(exclude)*/LICENSE' \
  ':(exclude)LICENSE' \
  ':(exclude).github/prd-banned-names.txt' \
  ':(exclude)packages/launcher/bin/' \
  ':(exclude)Cargo.lock' \
  ':(exclude)server/Cargo.lock' \
  2>/dev/null)

rc=0
for f in $files; do
	abs="$root/$f"
	[ -f "$abs" ] || continue
	# Skip binary files.
	file "$abs" 2>/dev/null | grep -q "text" || continue

	# grep for \bforge\b (case-insensitive), then filter out allowlisted
	# content patterns from the matches.
	hits=$(grep -inE '\bforge\b' "$abs" \
		| grep -ivF 'forge.db' \
		| grep -ivF 'ingenious-forge')

	if [ -n "$hits" ]; then
		printf 'FAIL  %s contains the old product name:\n' "$f"
		printf '%s\n' "$hits" | sed 's/^/        /'
		rc=1
	fi
done

[ $rc -eq 0 ] && echo "names: ok"
exit $rc
