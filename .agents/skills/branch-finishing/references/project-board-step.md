# Add the PR to the project board (step 6e)

The detail behind step 6e of `branch-finishing`.

Project board values (`PROJECT_NUMBER`, `PROJECT_OWNER`, `PROJECT_ID`,
`PROJECT_FIELD_ID`, `PROJECT_OPTION_ID`) are GitHub Project v2 internals
specific to one repository. They are documented here with defaults for this
repo; override them as environment variables for another repository.

```bash
PROJECT_NUMBER=${PROJECT_NUMBER:-34}
PROJECT_OWNER=${PROJECT_OWNER:-yokesh-ks}
gh project item-add "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" \
  --url <pr-url> --format json --jq .id
```

The linked issue's status should already be **In Review** via the board's
"Pull request linked to issue" workflow. If the PR does not link the
issue (no `Closes #N`), manually set the issue to **In Review**:

```bash
PROJECT_ID=${PROJECT_ID:-PVT_kwHOBAdtHM4BpdXc}
PROJECT_FIELD_ID=${PROJECT_FIELD_ID:-PVTSSF_lAHOBAdtHM4BpdXczhn47Y8}
PROJECT_OPTION_ID=${PROJECT_OPTION_ID:-011a42ee}
item=$(gh project item-list "$PROJECT_NUMBER" --owner "$PROJECT_OWNER" --format json --limit 500 \
  --jq '.items[] | select(.content.number==<n>) | .id')
gh project item-edit --project-id "$PROJECT_ID" --id "$item" \
  --field-id "$PROJECT_FIELD_ID" \
  --single-select-option-id "$PROJECT_OPTION_ID"
```
