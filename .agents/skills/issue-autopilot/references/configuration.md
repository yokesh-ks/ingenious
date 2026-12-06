# issue-autopilot configuration

Optional. With no file, the defaults below apply. A repository that wants
different defaults commits `.github/issue-autopilot.yml`. Command-line flags
override the file for one run.

```yaml
issue_autopilot:
  enabled: true              # false: the skill stops at once and says so
  filters:
    labels: []               # --label: issues must carry all of these
    issue_type: null         # --issue-type
    status: null             # --status (needs the read:project token scope)
    excluded_labels: []      # --exclude-label: added to the built-in list
    include_assigned: false  # --include-assigned
    include_epics: false     # --include-epics
  history:
    avoid_failed_runs: 5     # exclude issues from the last N failed or stopped runs; 0 = off
```

## Validation

Before step 2, check the file:

- Unknown keys, wrong types or a non-integer `avoid_failed_runs`: stop and
  name the key. Guessing what a misspelt key meant could widen the pool.
- `enabled: false`: stop and report that autopilot is disabled for this
  repository.

## Fixed, not configurable

These follow from the principles and from what an unasked-for PR needs, so
no setting turns them off:

- One issue and at most one PR per run.
- No auto-merge, no merge, no force-push, no push to the base branch.
- `pr-gate` must be `READY` before a PR is opened.
- Built-in excluded labels: `blocked`, `needs-decision`, `no-ai`, `epic`.
