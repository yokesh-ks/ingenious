# Research report template

Use for Technical, Deep, Competitive, Opportunity and AI technology modes.
Scale each section to the evidence available; omit sections with nothing to say.
Quick and Comparative modes do not use this template — Quick produces a cited
paragraph, Comparative produces a comparison table with a brief recommendation.

Save completed reports to `output/planning/<topic>/research.md`.

---

## Executive summary

2–4 sentences: what was investigated, the key finding, and the recommended action.

## Research objective and scope

- **Question:** <the research question>
- **Mode:** <quick / comparative / technical / deep / competitive / opportunity / AI technology>
- **Scope:** <what is in and out of scope>
- **Constraints:** <time, licence, stack, budget, etc.>

## Methodology

Which sources were consulted and in what order. Note which fetches failed and why.

## Key findings

Bullet list. Label each: **[verified]**, **[plausible]** or **[unverified]**.

- **[verified]** Claim — [Source: Title, URL, date]
- **[plausible]** Claim — [Source: Title, URL, date] (single source, no contradiction found)
- **[unverified]** Claim — reason (assumption / prediction / fetch failed)

## Technology and solution comparison

| Dimension | Option A | Option B | Option C |
|---|---|---|---|
| Licence | | | |
| Maturity / stability | | | |
| Integration effort | | | |
| Security posture | | | |
| Maintenance burden | | | |
| Performance | | | |
| Community / adoption | | | |

## Real-world adoption

Organisations or projects known to use each option, with source links.

## Technical feasibility

For the recommended option: stack fit, integration path, estimated complexity
(Low / Medium / High) and what drives the estimate. Do not estimate where
evidence is absent.

## Risks and limitations

What could go wrong; what evidence is missing; what contradicts the
recommendation; known gotchas from production use.

## Opportunities identified

For each opportunity found during phase 6:

| Opportunity | Type | PRD / process anchor | Proposed handoff |
|---|---|---|---|
| <description> | product gap / process / skill / infra | <section or file> | `issue-create` / `decision-records` / etc. |

## Recommendations

One clear recommendation per option or question evaluated:
- What to adopt and why.
- What to avoid and why.
- What needs further investigation before a decision.

## Suggested next steps

Ordered list. Name the responsible skill or person for each step.

1. ...
2. ...

## Open questions

What was not resolved and needs follow-up. Be specific.
