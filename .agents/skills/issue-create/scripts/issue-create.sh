#!/bin/bash
set -euo pipefail

# issue-create.sh - Single entry point for agent-driven GitHub issue creation
# Usage: issue-create.sh --type <type> --title <title> --body <body> [--parent <parent>] --area <area>... --priority <priority> [--effort <effort>] [--milestone <milestone>]

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 1

# Valid types
VALID_TYPES=("Epic" "Story" "Bug" "Chore")
# Valid area labels
VALID_AREAS=("area:agent" "area:web-ui" "area:board" "area:server" "area:launcher" "area:skills" "area:process" "area:docs")
# Valid priorities (map to P0, P1, P2)
VALID_PRIORITIES=("Critical" "High" "Low")
# Valid efforts (stories only)
VALID_EFFORTS=("XS" "S" "M" "L")

# Parse arguments
TYPE=""
TITLE=""
BODY=""
PARENT=""
AREAS=()
PRIORITY=""
EFFORT=""
MILESTONE=""

while [[ $# -gt 0 ]]; do
    case $1 in
        --type)
            [[ $# -ge 2 ]] || { echo "Missing value for --type" >&2; exit 1; }
            TYPE="$2"
            shift 2
            ;;
        --title)
            [[ $# -ge 2 ]] || { echo "Missing value for --title" >&2; exit 1; }
            TITLE="$2"
            shift 2
            ;;
        --body)
            [[ $# -ge 2 ]] || { echo "Missing value for --body" >&2; exit 1; }
            BODY="$2"
            shift 2
            ;;
        --parent)
            [[ $# -ge 2 ]] || { echo "Missing value for --parent" >&2; exit 1; }
            PARENT="$2"
            shift 2
            ;;
        --area)
            [[ $# -ge 2 ]] || { echo "Missing value for --area" >&2; exit 1; }
            AREAS+=("$2")
            shift 2
            ;;
        --priority)
            [[ $# -ge 2 ]] || { echo "Missing value for --priority" >&2; exit 1; }
            PRIORITY="$2"
            shift 2
            ;;
        --effort)
            [[ $# -ge 2 ]] || { echo "Missing value for --effort" >&2; exit 1; }
            EFFORT="$2"
            shift 2
            ;;
        --milestone)
            [[ $# -ge 2 ]] || { echo "Missing value for --milestone" >&2; exit 1; }
            MILESTONE="$2"
            shift 2
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 1
            ;;
    esac
done

# Validation functions
validate_type() {
    local type="$1"
    for valid in "${VALID_TYPES[@]}"; do
        if [[ "$type" == "$valid" ]]; then
            return 0
        fi
    done
    echo "Invalid type: $type. Must be one of: ${VALID_TYPES[*]}" >&2
    return 1
}

validate_title() {
    local title="$1"
    # Check for [#N]: subject format
    if [[ "$title" =~ ^\[#[0-9]+\]:[[:space:]].+ ]]; then
        return 0
    fi
    # Check for conventional commit format: type(scope)?: subject
    if [[ "$title" =~ ^(feat|fix|docs|chore|refactor|test|build|ci|perf|revert)(\(.+\))?:[[:space:]].+ ]]; then
        return 0
    fi
    # Check for Git's own Merge, Revert, fixup!, squash!, amend!
    if [[ "$title" =~ ^(Merge|Revert|fixup!|squash!|amend!) ]]; then
        return 0
    fi
    echo "Invalid title format: $title. Must be '[#N]: subject' or conventional commit format." >&2
    return 1
}

validate_areas() {
    local areas=("$@")
    for area in "${areas[@]}"; do
        local valid=0
        for valid_area in "${VALID_AREAS[@]}"; do
            if [[ "$area" == "$valid_area" ]]; then
                valid=1
                break
            fi
        done
        if [[ $valid -eq 0 ]]; then
            echo "Invalid area label: $area. Must be one of: ${VALID_AREAS[*]}" >&2
            return 1
        fi
    done
    return 0
}

validate_priority() {
    local priority="$1"
    for valid in "${VALID_PRIORITIES[@]}"; do
        if [[ "$priority" == "$valid" ]]; then
            return 0
        fi
    done
    echo "Invalid priority: $priority. Must be one of: ${VALID_PRIORITIES[*]}" >&2
    return 1
}

validate_effort() {
    local effort="$1"
    for valid in "${VALID_EFFORTS[@]}"; do
        if [[ "$effort" == "$valid" ]]; then
            return 0
        fi
    done
    echo "Invalid effort: $effort. Must be one of: ${VALID_EFFORTS[*]}" >&2
    return 1
}

validate_required_fields() {
    if (( ${#AREAS[@]} == 0 )); then
        echo "Area is required; provide at least one --area" >&2
        return 1
    fi
    if [[ -z "${BODY//[[:space:]]/}" ]]; then
        echo "Body is required; provide a non-empty --body" >&2
        return 1
    fi
}

validate_template_body() {
    local template=".github/ISSUE_TEMPLATE/$(printf '%s' "$TYPE" | tr '[:upper:]' '[:lower:]').yml"
    [[ -f "$template" ]] || {
        echo "Issue template not found: $template" >&2
        return 1
    }

    local required_labels
    required_labels=$(awk '
        /^  - type: / {
            if (label != "" && required == 1) print label
            label=""
            required=0
        }
        /^      label: / {
            sub(/^      label: /, "")
            gsub(/^"|"$/, "")
            label=$0
        }
        /^      required: true$/ {
            required=1
        }
        END {
            if (label != "" && required == 1) print label
        }
    ' "$template")

    while IFS= read -r label; do
        [[ -z "$label" ]] && continue
        if ! grep -Fq "### $label" <<<"$BODY"; then
            echo "Body is missing required template section: $label" >&2
            return 1
        fi
    done <<<"$required_labels"
}

# Run validations
validate_type "$TYPE" || exit 1
validate_title "$TITLE" || exit 1
if (( ${#AREAS[@]} > 0)); then
    validate_areas "${AREAS[@]}" || exit 1
fi
validate_priority "$PRIORITY" || exit 1
validate_required_fields || exit 1
validate_template_body || exit 1

if [[ "$TYPE" == "Story" ]]; then
    if [[ -z "$EFFORT" ]]; then
        echo "Effort is required for Story type" >&2
        exit 1
    fi
    validate_effort "$EFFORT" || exit 1
fi

if [[ "$TYPE" == "Epic" && -z "$MILESTONE" ]]; then
    echo "Milestone is required for Epic type" >&2
    exit 1
fi

# Check gh CLI is available and authenticated
if ! command -v gh &> /dev/null; then
    echo "gh CLI not found. Please install GitHub CLI." >&2
    exit 1
fi

if ! gh auth status &> /dev/null; then
    echo "gh CLI not authenticated. Run 'gh auth login'." >&2
    exit 1
fi

# Build labels array
LABELS=("$TYPE")
for area in "${AREAS[@]}"; do
    LABELS+=("$area")
done

# Map priority to label
case "$PRIORITY" in
    "Critical") LABELS+=("P0") ;;
    "High") LABELS+=("P1") ;;
    "Low") LABELS+=("P2") ;;
esac

# Add effort label for stories
if [[ "$TYPE" == "Story" && -n "$EFFORT" ]]; then
    LABELS+=("size:$EFFORT")
fi

# Create temp file for body
TEMP_BODY=$(mktemp)
echo "$BODY" > "$TEMP_BODY"

# Build gh issue create command
GH_CMD=(gh issue create --type "$TYPE" --title "$TITLE" --body-file "$TEMP_BODY")
for label in "${LABELS[@]}"; do
    GH_CMD+=(--label "$label")
done

# Add milestone for epics
if [[ "$TYPE" == "Epic" && -n "$MILESTONE" ]]; then
    GH_CMD+=(--milestone "$MILESTONE")
fi

# Create the issue
echo "Creating issue..." >&2
ISSUE_OUTPUT=$("${GH_CMD[@]}" 2>&1)
CREATE_EXIT=$?

# Clean up temp file
rm -f "$TEMP_BODY"

if [[ $CREATE_EXIT -ne 0 ]]; then
    echo "Failed to create issue: $ISSUE_OUTPUT" >&2
    exit 1
fi

# Extract issue number from output (format: https://github.com/owner/repo/issues/123)
ISSUE_URL=$(echo "$ISSUE_OUTPUT" | grep -o 'https://github.com/[^/]*/[^/]*/issues/[0-9]*')
if [[ -z "$ISSUE_URL" ]]; then
    echo "Could not extract issue URL from output: $ISSUE_OUTPUT" >&2
    exit 1
fi

ISSUE_NUMBER=$(echo "$ISSUE_URL" | grep -o '[0-9]*$')
echo "Created issue #$ISSUE_NUMBER" >&2

# Link as sub-issue if parent provided
if [[ -n "$PARENT" ]]; then
    echo "Linking as sub-issue of #$PARENT..." >&2
    if ! gh issue edit "$ISSUE_NUMBER" --parent "$PARENT" >/dev/null 2>&1; then
        echo "Failed to link issue #$ISSUE_NUMBER as sub-issue of #$PARENT" >&2
        exit 1
    fi
fi

# Add to project board
echo "Adding to project board..." >&2
REPO=$(gh repo view --json nameWithOwner --jq .nameWithOwner 2>/dev/null)
PROJECT_OWNER=$(gh repo view --json owner --jq .owner.login 2>/dev/null)
PROJECT_NUMBER="${GH_PROJECT_NUMBER:-34}"

if [[ -z "$REPO" || -z "$PROJECT_OWNER" ]]; then
    echo "Could not determine repository or project owner" >&2
    exit 1
fi

PROJECT_ID=$(gh project view "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" --format json --jq .id 2>/dev/null)
if [[ -z "$PROJECT_ID" ]]; then
    echo "Could not resolve project $PROJECT_NUMBER for $PROJECT_OWNER" >&2
    exit 1
fi

if ! ITEM_ID=$(gh project item-add "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" --url "https://github.com/$REPO/issues/$ISSUE_NUMBER" --format json --jq .id 2>/dev/null); then
    echo "Failed to add issue #$ISSUE_NUMBER to project $PROJECT_NUMBER" >&2
    exit 1
fi
if [[ -z "$ITEM_ID" ]]; then
    echo "Project did not return an item ID for issue #$ISSUE_NUMBER" >&2
    exit 1
fi

FIELD_DATA=$(gh project field-list "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" --format json 2>/dev/null)
if [[ -z "$FIELD_DATA" ]]; then
    echo "Could not resolve project fields for $PROJECT_NUMBER" >&2
    exit 1
fi

set_project_field() {
    local field_name="$1"
    local option_name="$2"
    local field_id
    local option_id

    field_id=$(jq -r --arg name "$field_name" '.fields[]? | select(.name == $name) | .id' <<<"$FIELD_DATA")
    option_id=$(jq -r --arg field "$field_name" --arg option "$option_name" \
        '.fields[]? | select(.name == $field) | .options[]? | select(.name == $option) | .id' <<<"$FIELD_DATA")

    if [[ -z "$field_id" || -z "$option_id" ]]; then
        echo "Could not resolve project field '$field_name' option '$option_name'" >&2
        return 1
    fi
    gh project item-edit --project-id "$PROJECT_ID" --id "$ITEM_ID" \
        --field-id "$field_id" --single-select-option-id "$option_id" >/dev/null
}

if ! set_project_field "Status" "Backlog"; then
    exit 1
fi

case "$PRIORITY" in
    "Critical") PRIORITY_OPTION="P0" ;;
    "High") PRIORITY_OPTION="P1" ;;
    "Low") PRIORITY_OPTION="P2" ;;
esac
if ! set_project_field "Priority" "$PRIORITY_OPTION"; then
    exit 1
fi

if [[ "$TYPE" == "Story" && -n "$EFFORT" ]]; then
    if ! set_project_field "Size" "$EFFORT"; then
        exit 1
    fi
fi

if [[ "$TYPE" == "Epic" && -n "$MILESTONE" ]]; then
    PHASE_OPTION="$MILESTONE"
    case "$MILESTONE" in
        "Phase 0 — Foundation") PHASE_OPTION="Phase 0" ;;
        "Phase 1 — MVP") PHASE_OPTION="Phase 1" ;;
        "Phase 2 — v1.0") PHASE_OPTION="Phase 2" ;;
        "Phase 3 — Forge Board") PHASE_OPTION="Phase 3" ;;
        "Phase 4 — Cloud") PHASE_OPTION="Phase 4" ;;
    esac
    if ! set_project_field "Phase" "$PHASE_OPTION"; then
        exit 1
    fi
fi

# Output the issue number for the caller
echo "$ISSUE_NUMBER"