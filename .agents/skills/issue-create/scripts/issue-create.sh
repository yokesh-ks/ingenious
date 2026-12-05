#!/bin/bash
set -uo pipefail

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
            TYPE="$2"
            shift 2
            ;;
        --title)
            TITLE="$2"
            shift 2
            ;;
        --body)
            BODY="$2"
            shift 2
            ;;
        --parent)
            PARENT="$2"
            shift 2
            ;;
        --area)
            AREAS+=("$2")
            shift 2
            ;;
        --priority)
            PRIORITY="$2"
            shift 2
            ;;
        --effort)
            EFFORT="$2"
            shift 2
            ;;
        --milestone)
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

# Run validations
validate_type "$TYPE" || exit 1
validate_title "$TITLE" || exit 1
validate_areas "${AREAS[@]}" || exit 1
validate_priority "$PRIORITY" || exit 1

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

# Set Priority and Effort Issue Fields via gh api
# Priority field mapping
PRIORITY_FIELD_VALUE=""
case "$PRIORITY" in
    "Critical") PRIORITY_FIELD_VALUE="P0" ;;
    "High") PRIORITY_FIELD_VALUE="P1" ;;
    "Low") PRIORITY_FIELD_VALUE="P2" ;;
esac

# Set Priority field
if [[ -n "$PRIORITY_FIELD_VALUE" ]]; then
    echo "Setting Priority field to $PRIORITY_FIELD_VALUE..." >&2
    gh api --method PATCH "repos/yokesh-ks/ingenious-forge/issues/$ISSUE_NUMBER" \
        -f "fields[Priority]=$PRIORITY_FIELD_VALUE" >/dev/null 2>&1 || true
fi

# Set Effort field for stories
if [[ "$TYPE" == "Story" && -n "$EFFORT" ]]; then
    echo "Setting Effort field to $EFFORT..." >&2
    gh api --method PATCH "repos/yokesh-ks/ingenious-forge/issues/$ISSUE_NUMBER" \
        -f "fields[Effort]=$EFFORT" >/dev/null 2>&1 || true
fi

# Link as sub-issue if parent provided
if [[ -n "$PARENT" ]]; then
    echo "Linking as sub-issue of #$PARENT..." >&2
    gh issue edit "$ISSUE_NUMBER" --parent "$PARENT" >/dev/null 2>&1 || true
fi

# Add to project board (Project 34)
echo "Adding to project board..." >&2
ITEM_ID=$(gh project item-add 34 --owner yokesh-ks --url "https://github.com/yokesh-ks/ingenious-forge/issues/$ISSUE_NUMBER" --format json --jq .id 2>/dev/null || true)

if [[ -n "$ITEM_ID" ]]; then
    # Set Status to Backlog (default for new items)
    # Status field ID: PVTSSF_lAHOBAdtHM4BpdXczhn47Y8
    # Backlog option ID: fdb23e39
    gh project item-edit --project-id PVT_kwHOBAdtHM4BpdXc --id "$ITEM_ID" \
        --field-id PVTSSF_lAHOBAdtHM4BpdXczhn47Y8 --single-select-option-id fdb23e39 >/dev/null 2>&1 || true
    
    # Set Priority field on project
    PRIORITY_FIELD_ID="PVTSSF_lAHOBAdtHM4BpdXczhn6_y8"
    case "$PRIORITY" in
        "Critical") PRIORITY_OPTION_ID="d08c3f9a" ;;
        "High") PRIORITY_OPTION_ID="75517596" ;;
        "Low") PRIORITY_OPTION_ID="2b0747d7" ;;
    esac
    gh project item-edit --project-id PVT_kwHOBAdtHM4BpdXc --id "$ITEM_ID" \
        --field-id "$PRIORITY_FIELD_ID" --single-select-option-id "$PRIORITY_OPTION_ID" >/dev/null 2>&1 || true
    
    # Set Size field on project for stories
    if [[ "$TYPE" == "Story" && -n "$EFFORT" ]]; then
        SIZE_FIELD_ID="PVTSSF_lAHOBAdtHM4BpdXczhn6_0o"
        case "$EFFORT" in
            "XS") SIZE_OPTION_ID="58c8132b" ;;
            "S") SIZE_OPTION_ID="ecae9bfa" ;;
            "M") SIZE_OPTION_ID="42f7c129" ;;
            "L") SIZE_OPTION_ID="0b773a21" ;;
        esac
        gh project item-edit --project-id PVT_kwHOBAdtHM4BpdXc --id "$ITEM_ID" \
            --field-id "$SIZE_FIELD_ID" --single-select-option-id "$SIZE_OPTION_ID" >/dev/null 2>&1 || true
    fi
    
    # Set Phase field on project for epics
    if [[ "$TYPE" == "Epic" && -n "$MILESTONE" ]]; then
        PHASE_FIELD_ID="PVTSSF_lAHOBAdtHM4BpdXczhn6_0w"
        case "$MILESTONE" in
            "Phase 0 — Foundation") PHASE_OPTION_ID="33879dff" ;;
            "Phase 1 — MVP") PHASE_OPTION_ID="89b5dcfa" ;;
            "Phase 2 — v1.0") PHASE_OPTION_ID="92a79d08" ;;
            "Phase 3 — Board") PHASE_OPTION_ID="802b4bb6" ;;
            "Phase 4 — Cloud") PHASE_OPTION_ID="f19a827e" ;;
        esac
        if [[ -n "$PHASE_OPTION_ID" ]]; then
            gh project item-edit --project-id PVT_kwHOBAdtHM4BpdXc --id "$ITEM_ID" \
                --field-id "$PHASE_FIELD_ID" --single-select-option-id "$PHASE_OPTION_ID" >/dev/null 2>&1 || true
        fi
    fi
fi

# Output the issue number for the caller
echo "$ISSUE_NUMBER"