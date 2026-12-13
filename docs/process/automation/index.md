# Scheduled Agents

Ingenious runs five cloud-scheduled agents to actively maintain pipeline health without manual monitoring. Each agent is a recurring Claude Code cloud task created with the `schedule` skill and runs with the permissions defined in [`../agent-permissions.md`](../agent-permissions.md).

**Principle:** no scheduled agent merges PRs, pushes to `main`, or deletes branches without maintainer approval.

## Agents

| Agent | Schedule | Mode | Purpose |
|-------|----------|------|---------|
| [issue-autopilot](issue-autopilot.md) | Every 2 hours | **Acts** | Pick a P0/P1-first issue and build it to a PR; pauses when 3 open PRs are unreviewed |
| [triage-sweep](triage-sweep.md) | Every 6 hours | **Acts** | Label and route untriaged Backlog issues; advance to Todo |
| [pr-health-check](pr-health-check.md) | Every hour, Mon–Fri 08:00–18:00 UTC | **Acts** | Fix auto-fixable CI failures and address open review comments on every open PR |
| [merge-ready-nudge](merge-ready-nudge.md) | Daily at 09:00 UTC | Reports | Post a daily list of PRs that are CI green + approved and waiting for maintainer merge |
| [branch-cleanup](branch-cleanup.md) | Sundays at 05:30 UTC | Proposes | List stale branches; never deletes without explicit maintainer reply |

## Managing schedules

```bash
# List all scheduled agents
/schedule list

# Pause an agent
/schedule pause triage-sweep

# Resume a paused agent
/schedule resume triage-sweep

# Run once immediately (for testing)
/schedule run triage-sweep now

# Delete a scheduled agent
/schedule delete branch-cleanup
```

## Adding a new scheduled agent

1. Create a new file in `docs/process/automation/` following the existing format.
2. State its schedule, skill invoked, trigger conditions, permissions needed, and expected output.
3. Confirm it never merges PRs, pushes to `main`, or deletes branches without approval.
4. Add a row to the table above.
5. Invoke `/schedule` to create it.
6. Run it once immediately to verify output.

## References

- `schedule` skill — creates and manages cloud scheduled tasks
- [`../agent-permissions.md`](../agent-permissions.md) — what agents may do without asking
- [`../working-agreements.md`](../working-agreements.md) — how agents claim work and avoid collisions
