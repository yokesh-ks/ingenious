#!/bin/sh
# Check every project skill in .agents/skills/ against the Agent Skills
# specification (frontmatter fields and limits) and the Ingenious rules in
# docs/agent-skills/standards.md (relative links, the .claude/skills/
# symlink, LICENSE and NOTICE, registration in AGENTS.md). CI job: skills.
#
# The checks live in skill-creator's check_skill.py so that skill and CI
# apply the same rules; this wrapper only gives CI a stable entry point.
#
# Usage: scripts/check-skills.sh [<name> ...]   (default: every skill)

root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/.agents/skills/skill-creator/scripts/check_skill.py" "$@"
