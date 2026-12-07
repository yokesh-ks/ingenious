#!/bin/sh
# Validate SOP structure with agent-sop's validate_sop.py. POSIX sh.
# CI job: sop.
#
# Checks every tracked *.sop.md file and the SOPs bundled in
# .agents/skills/agent-sop/references/*.md. The validator rejects any
# file not named *.sop.md, but the references use the same structure, so
# each one is validated as a temporary *.sop.md copy.
#
# Usage: scripts/check-sop.sh

root=$(cd "$(dirname "$0")/.." && pwd)
validator=$root/.agents/skills/agent-sop/scripts/validate_sop.py
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

count=0
failed=0
files=$(cd "$root" && git ls-files '*.sop.md' '.agents/skills/agent-sop/references/*.md')
for f in $files; do
	count=$((count + 1))
	case $f in
	*.sop.md) target=$root/$f ;;
	*)
		target=$tmp/$(basename "$f" .md).sop.md
		cp "$root/$f" "$target"
		;;
	esac
	if python3 "$validator" "$target" >"$tmp/out" 2>&1; then
		printf 'ok    %s\n' "$f"
	else
		failed=$((failed + 1))
		printf 'FAIL  %s\n' "$f"
		# Show the errors, or the end of the output if the validator stopped
		# before reporting one.
		{ grep '❌' "$tmp/out" || tail -n 5 "$tmp/out"; } | sed 's/^/        /'
	fi
done

echo "sop: $count checked, $failed failed"
[ "$failed" -eq 0 ]
