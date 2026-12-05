---
name: issue-create
description: Use when an agent needs to create a GitHub issue (Epic, Story, Bug, or Chore) with correct type, fields, sub-issue link, and project board status. Every skill that currently calls `gh issue create` directly will invoke this skill instead.
---

# Issue Create

The single entry point for all agent-driven GitHub issue creation. Ensures every issue is created consistently with the correct type, fields, sub-issue link and project board status.

## When not to use it

- Human-driven issue creation through the GitHub web UI.
- Creating issues outside the `yokesh-ks/ingenious-forge` repository.
- One-off manual issue creation where the full automation is not needed.

## Workflow

1. **Validate inputs.** Check that `type` is one of `Epic`, `Story`, `Bug`, `Chore`; `title` matches the naming convention (`[#N]: subject` or conventional commit); `area` labels are valid; `priority` is `Critical`, `High`, or `Low`; `effort` (stories only) is `XS`, `S`, `M`, or `L`.

2. **Validate and assemble the body.** Require a non-empty `body`. Read the matching `.github/ISSUE_TEMPLATE/<type>.yml`, require each template field marked `required: true`, and assemble a Markdown body with `### <Label>` sections. Write the body to a temporary file.

3. **Create the issue.** Run `gh issue create --type <type> --title "<title>" --body-file <temp-file> --label <labels>` to create the issue. Capture the new issue number.

4. **Set Issue Fields.** Use `gh api` to set the Priority and Effort (for stories) custom fields on the issue.

5. **Link as sub-issue.** If `parent` is provided, run `gh issue edit <new-issue> --parent <parent>` to link it as a sub-issue.

6. **Add to project board.** Use `gh project item-add 34 --owner yokesh-ks --url https://github.com/yokesh-ks/ingenious-forge/issues/<new-issue>` to add the issue to project 34. Then set the Status field to `Backlog` (default for new items).

7. **Return the issue number.** Output the new issue number for the caller.

## Inputs

| Parameter | Required | Description |
|-----------|----------|-------------|
| `type` | Yes | Issue type: `Epic`, `Story`, `Bug`, `Chore` |
| `title` | Yes | Issue title, validated against naming convention |
| `body` | Yes | Issue body assembled from template fields |
| `parent` | No | Parent issue number for sub-issue linking |
| `area` | Yes | One or more area labels (e.g., `area:agent`, `area:web-ui`) |
| `priority` | Yes | Priority: `Critical`, `High`, `Low` (maps to P0, P1, P2) |
| `effort` | Stories only | Effort: `XS`, `S`, `M`, `L` |
| `milestone` | Epics only | Phase milestone for product epics |

## Outputs

- New issue number (stdout)
- Issue created on GitHub with correct labels, fields, and project board status

## Red flags

- Title does not match `[#N]: subject` or conventional commit format — reject and ask for correction.
- Invalid area label — reject and list valid options.
- Missing required fields for the issue type — reject with specific missing field names.
- `gh` CLI not authenticated — fail with clear error message.

## Provenance

Adapted from the issue creation patterns in `roadmap-planning` and `auto-ship` skills in this repository. Forge kept the consistent issue creation flow, template-based body assembly, and project board integration; it unified the previously scattered `gh issue create` calls into a single reusable skill.
