#!/usr/bin/env python3
"""
issue_create.py - Single entry point for agent-driven GitHub issue creation
Usage: issue_create.py --type <type> --title <title> --body <body> [--parent <parent>] --area <area>... [--milestone <milestone>]
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import List, Optional


def load_issue_types() -> List[str]:
    """Load valid issue types from .github/issue-types.json"""
    try:
        with open(".github/issue-types.json") as f:
            data = json.load(f)
        return [item["name"] for item in data]
    except (FileNotFoundError, json.JSONDecodeError, KeyError) as e:
        print(f"Warning: Could not load issue types from .github/issue-types.json: {e}", file=sys.stderr)
        # Fallback to hardcoded defaults
        return ["Epic", "Story", "Bug", "Task"]


def load_area_labels() -> List[str]:
    """Load valid area labels from .github/labels.json"""
    try:
        with open(".github/labels.json") as f:
            data = json.load(f)
        # Filter for area:* labels only
        return [item["name"] for item in data if item["name"].startswith("area:")]
    except (FileNotFoundError, json.JSONDecodeError, KeyError) as e:
        print(f"Warning: Could not load area labels from .github/labels.json: {e}", file=sys.stderr)
        # Fallback to hardcoded defaults
        return [
            "area:agent", "area:web-ui", "area:board", "area:server",
            "area:launcher", "area:skills", "area:process", "area:docs"
        ]


# Valid types (loaded from .github/issue-types.json)
VALID_TYPES = load_issue_types()
# Valid area labels (loaded from .github/labels.json)
VALID_AREAS = load_area_labels()



def run_cmd(cmd: List[str], check: bool = True, capture: bool = True) -> subprocess.CompletedProcess:
    """Run a command and return the result."""
    result = subprocess.run(cmd, capture_output=capture, text=True, check=check)
    return result


def validate_type(type_str: str) -> bool:
    """Validate issue type."""
    if type_str in VALID_TYPES:
        return True
    print(f"Invalid type: {type_str}. Must be one of: {', '.join(VALID_TYPES)}", file=sys.stderr)
    return False


def validate_title(title: str) -> bool:
    """Validate title format."""
    # Check for [#N]: subject format
    if re.match(r'^\[#[0-9]+\]:\s.+', title):
        return True
    # Check for conventional commit format: type(scope)?: subject
    if re.match(r'^(feat|fix|docs|chore|refactor|test|build|ci|perf|revert)(\(.+\))?:\s.+', title):
        return True
    # Check for Git's own Merge, Revert, fixup!, squash!, amend!
    if re.match(r'^(Merge|Revert|fixup!|squash!|amend!)', title):
        return True
    print(f"Invalid title format: {title}. Must be '[#N]: subject' or conventional commit format.", file=sys.stderr)
    return False


def validate_areas(areas: List[str]) -> bool:
    """Validate area labels."""
    for area in areas:
        if area not in VALID_AREAS:
            print(f"Invalid area label: {area}. Must be one of: {', '.join(VALID_AREAS)}", file=sys.stderr)
            return False
    return True


def validate_required_fields(areas: List[str], body: str) -> bool:
    """Validate required fields."""
    if not areas:
        print("Area is required; provide at least one --area", file=sys.stderr)
        return False
    if not body.strip():
        print("Body is required; provide a non-empty --body", file=sys.stderr)
        return False
    return True


def validate_template_body(type_str: str, body: str) -> bool:
    """Validate body against issue template without external dependencies."""
    template_path = Path(f".github/ISSUE_TEMPLATE/{type_str.lower()}.yml")
    if not template_path.exists():
        print(f"Issue template not found: {template_path}", file=sys.stderr)
        return False

    # Parse only the fields we need using a simple line-by-line approach.
    # We look for `label:` values paired with `required: true` in the same
    # block (attributes: or validations:).
    required_labels: List[str] = []
    with open(template_path) as f:
        lines = f.readlines()

    current_label: Optional[str] = None
    current_required = False
    in_body_section = False

    for line in lines:
        stripped = line.strip()
        if stripped == "body:":
            in_body_section = True
            continue
        if not in_body_section:
            continue
        # New list item starts a new field block.
        if re.match(r'^- ', line):
            if current_label and current_required:
                required_labels.append(current_label)
            current_label = None
            current_required = False
        elif re.match(r'^\s+label:\s*', line):
            m = re.match(r'^\s+label:\s*["\']?(.+?)["\']?\s*$', line)
            if m:
                current_label = m.group(1).strip("'\"")
        elif re.match(r'^\s+required:\s*true', line):
            current_required = True

    if current_label and current_required:
        required_labels.append(current_label)

    for label in required_labels:
        if f"### {label}" not in body:
            print(f"Body is missing required template section: {label}", file=sys.stderr)
            return False

    return True


def check_gh_cli() -> bool:
    """Check if gh CLI is available and authenticated."""
    try:
        run_cmd(["gh", "--version"], check=False)
    except FileNotFoundError:
        print("gh CLI not found. Please install GitHub CLI.", file=sys.stderr)
        return False

    result = run_cmd(["gh", "auth", "status"], check=False, capture=True)
    if result.returncode != 0:
        print("gh CLI not authenticated. Run 'gh auth login'.", file=sys.stderr)
        return False

    return True


def get_repo_info() -> tuple:
    """Get repository and project owner info."""
    result = run_cmd(["gh", "repo", "view", "--json", "nameWithOwner,owner", "--jq", ".nameWithOwner,.owner.login"])
    if result.returncode != 0:
        return None, None

    lines = result.stdout.strip().split('\n')
    if len(lines) >= 2:
        return lines[0], lines[1]
    return None, None


def get_project_id(project_number: str, project_owner: str) -> Optional[str]:
    """Get project ID."""
    result = run_cmd([
        "gh", "project", "view", project_number,
        "--owner", project_owner,
        "--format", "json", "--jq", ".id"
    ], check=False)
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def add_to_project(project_number: str, project_owner: str, issue_url: str) -> Optional[str]:
    """Add issue to project board."""
    result = run_cmd([
        "gh", "project", "item-add", project_number,
        "--owner", project_owner,
        "--url", issue_url,
        "--format", "json", "--jq", ".id"
    ], check=False)
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def get_project_fields(project_number: str, project_owner: str) -> Optional[dict]:
    """Get project field data."""
    result = run_cmd([
        "gh", "project", "field-list", project_number,
        "--owner", project_owner,
        "--format", "json"
    ], check=False)
    if result.returncode != 0:
        return None
    return json.loads(result.stdout)


def set_project_field(project_id: str, item_id: str, field_name: str, option_name: str, field_data: dict) -> bool:
    """Set a project field value."""
    field_id = None
    option_id = None

    for field in field_data.get("fields", []):
        if field.get("name") == field_name:
            field_id = field.get("id")
            for option in field.get("options", []):
                if option.get("name") == option_name:
                    option_id = option.get("id")
                    break
            break

    if not field_id or not option_id:
        print(f"Could not resolve project field '{field_name}' option '{option_name}'", file=sys.stderr)
        return False

    result = run_cmd([
        "gh", "project", "item-edit",
        "--project-id", project_id,
        "--id", item_id,
        "--field-id", field_id,
        "--single-select-option-id", option_id
    ], check=False)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description="Create GitHub issue with validation")
    parser.add_argument("--type", required=True, choices=VALID_TYPES, help="Issue type")
    parser.add_argument("--title", required=True, help="Issue title")
    parser.add_argument("--body", help="Issue body")
    parser.add_argument("--body-file", help="Path to a file holding the issue body (alternative to --body)")
    parser.add_argument("--parent", help="Parent issue number")
    parser.add_argument("--area", action="append", required=True, choices=VALID_AREAS, help="Area label(s)")
    parser.add_argument("--milestone", help="Milestone (for Epic type)")
    args = parser.parse_args()

    if args.body_file:
        args.body = Path(args.body_file).read_text()
    if not args.body:
        print("Provide --body or --body-file", file=sys.stderr)
        sys.exit(1)

    # Run validations
    if not validate_type(args.type):
        sys.exit(1)
    if not validate_title(args.title):
        sys.exit(1)
    if not validate_areas(args.area):
        sys.exit(1)
    if not validate_required_fields(args.area, args.body):
        sys.exit(1)
    if not validate_template_body(args.type, args.body):
        sys.exit(1)

    if args.type == "Epic" and not args.milestone:
        print("Milestone is required for Epic type", file=sys.stderr)
        sys.exit(1)

    # Check gh CLI
    if not check_gh_cli():
        sys.exit(1)

    # Type is GitHub's native Issue Type (set via --type below), not a
    # label: .github/labels.json defines no story/epic/bug/task label.
    labels = args.area

    # Create temp file for body
    with tempfile.NamedTemporaryFile(mode='w', suffix='.md', delete=False) as f:
        f.write(args.body)
        temp_body = f.name

    try:
        # Build gh issue create command
        gh_cmd = ["gh", "issue", "create", "--type", args.type, "--title", args.title, "--body-file", temp_body]
        for label in labels:
            gh_cmd.extend(["--label", label])

        # Add milestone for epics
        if args.type == "Epic" and args.milestone:
            gh_cmd.extend(["--milestone", args.milestone])

        # Create the issue
        print("Creating issue...", file=sys.stderr)
        result = run_cmd(gh_cmd, check=False)
        if result.returncode != 0:
            print(f"Failed to create issue: {result.stderr}", file=sys.stderr)
            sys.exit(1)

        # Extract issue number from output
        issue_url_match = re.search(r'https://github.com/[^/]*/[^/]*/issues/(\d+)', result.stdout)
        if not issue_url_match:
            print(f"Could not extract issue URL from output: {result.stdout}", file=sys.stderr)
            sys.exit(1)

        issue_number = issue_url_match.group(1)
        print(f"Created issue #{issue_number}", file=sys.stderr)

        # Link as sub-issue if parent provided
        if args.parent:
            print(f"Linking as sub-issue of #{args.parent}...", file=sys.stderr)
            result = run_cmd(["gh", "issue", "edit", issue_number, "--parent", args.parent], check=False)
            if result.returncode != 0:
                print(f"Failed to link issue #{issue_number} as sub-issue of #{args.parent}", file=sys.stderr)
                sys.exit(1)

        # Add to project board
        print("Adding to project board...", file=sys.stderr)
        repo, project_owner = get_repo_info()
        if not repo or not project_owner:
            print("Could not determine repository or project owner", file=sys.stderr)
            sys.exit(1)

        project_number = os.environ.get("GH_PROJECT_NUMBER", "34")
        project_id = get_project_id(project_number, project_owner)
        if not project_id:
            print(f"Could not resolve project {project_number} for {project_owner}", file=sys.stderr)
            sys.exit(1)

        item_id = add_to_project(project_number, project_owner, f"https://github.com/{repo}/issues/{issue_number}")
        if not item_id:
            print(f"Failed to add issue #{issue_number} to project {project_number}", file=sys.stderr)
            sys.exit(1)

        field_data = get_project_fields(project_number, project_owner)
        if not field_data:
            print(f"Could not resolve project fields for {project_number}", file=sys.stderr)
            sys.exit(1)

        # Set Status to Backlog
        if not set_project_field(project_id, item_id, "Status", "Backlog", field_data):
            sys.exit(1)

        # Output the issue number for the caller
        print(issue_number)

    finally:
        # Clean up temp file
        Path(temp_body).unlink(missing_ok=True)


if __name__ == "__main__":
    main()