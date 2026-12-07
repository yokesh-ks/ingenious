# Skill ecosystem

How Ingenious's project skills cover the development process, and which
external skill collections were evaluated for it (issue #335). Use it with
`find-skills` before adding a skill: if a category below is covered, extend
the existing skill instead of adding a second one.

Evaluated on 2026-12-06 by reading each repository's `SKILL.md` files at
its default-branch head, not only its README.

## Coverage by area

| Area | Project skills | Gap left |
| --- | --- | --- |
| Product planning and requirements | `roadmap-planning`, `agent-sop` (`pdd`), `grilling`, `adhd`, `plan-analysis` | — |
| Issue and project management | `issue-create`, `issue-triage`, `issue-autopilot`, `create-branch`, `roadmap-planning`, `epic-health` | — |
| Architecture and technical design | `decision-records`, `adhd`, `stack-recon`, `code-graph`, `diagram-design` | — |
| Development workflow | `workspace-setup`, `agent-sop` (`code-assist`), `tdd`, `systematic-debugging`, `write-commit`, `handoff` | — |
| Code quality and PR automation | `change-review`, `simplicity-review`, `pr-gate`, `pr-creator`, `pr-heal`, `address-pr-comments`, `branch-finishing`, `branch-cleanup`, `pr-sweep`, `dependency-check` | — |
| Testing and QA | `tdd`, `verify-before-done`, `pr-gate`, `webapp-testing` | No end-to-end suite in CI (by choice) |
| UI/UX and design consistency | `frontend-design`, `web-design-guidelines`, `webapp-testing` | — |
| Research and knowledge | `deep-research`, `signal-intake`, `stack-recon`, `code-graph` | — |
| Documentation and diagrams | `decision-records`, `retrospective`, `diagram-design`, `humanizer` | — |
| Agent orchestration | `auto-ship`, `dependency-check`, `pr-heal`, `handoff` | — |
| Skill management | `skill-creator` (with `references/writing-for-agents.md`), `skill-reviewer`, `find-skills` | — |
| Release | `release-launch` | — |

Ten skills came from this evaluation, in two passes: first
`systematic-debugging`, `simplicity-review` and `frontend-design`, then
`grilling`, `handoff`, `humanizer`, `diagram-design`, `webapp-testing`
and `code-graph`, plus the writing-for-agents reference in
`skill-creator`.

## How the skills chain

```mermaid
flowchart LR
    Plan[roadmap-planning] --> Grill[grilling] --> PDD[pdd] --> Build[code-assist]
    Build --> UI[frontend-design] --> Look[webapp-testing]
    Build --> Debug[systematic-debugging]
    Build --> Verify[verify-before-done] --> Review[change-review + simplicity-review]
    Review --> Finish[branch-finishing]
    Build -. paused .-> Handoff[handoff]
```

The main build path, with the side skills it calls. Drawn from the Front
door section of `AGENTS.md`.

## What was adopted

| Skill | Source | Why |
| --- | --- | --- |
| `systematic-debugging` | obra/superpowers `systematic-debugging` + mattpocock/skills `diagnosing-bugs` (MIT) | No skill covered root-cause debugging; `pr-gate` and `pr-heal` only say "find the root cause". The two upstreams overlap; the merge keeps the feedback-loop-first method of one and the three-fix stop of the other. |
| `simplicity-review` | StarQuant/ponytail-skill `ponytail-review` + `ponytail-audit` (MIT) | Principle VIII had no reviewer. `change-review` checks YAGNI only when receiving feedback. Added a `viii:` tag for dependencies outside PRD §8. |
| `frontend-design` | New, with ideas from anthropics/skills `frontend-design` and pbakaus/impeccable (Apache-2.0) | The last open item on issue #335. Upstream skills push towards a fresh aesthetic per brief; Ingenious already has a design system in `docs/design/`, so the skill applies it rather than inventing one. No text copied. |
| `grilling` | mattpocock/skills `grilling` (MIT) | Stories reached `pdd` with open decisions. Frontier rounds with recommended answers settle them first. |
| `handoff` | mattpocock/skills `handoff` (MIT) | The working agreements require a handoff comment, but nothing wrote it. The skill builds it from fresh `git` and check output. |
| `humanizer` | blader/humanizer (MIT) | PR bodies, issues and docs are mostly agent-written. The 26 patterns are vendored as a reference; the workflow adds Principle VII and British spelling. |
| `diagram-design` | cathrynlavery/diagram-design (MIT) | Diagrams had no guidance. Kept its discipline (deletion, node budget, one focal point, connector rules) but made Mermaid the default, which needs no tool. The 54-type HTML system was not vendored. |
| `webapp-testing` | anthropics/skills `webapp-testing` (Apache-2.0) | Nothing let an agent see the rendered UI. Uses the Playwright already in `apps/web` (no new dependency) through a new `snapshot.mjs`; the upstream Python scripts were not used. |
| `code-graph` | Graphify-Labs/graphify (Apache-2.0) | Structural questions cost many file reads. Code-only, offline extraction with every model backend off; installing the tool and ignoring `graphify-out/` need the maintainer. |
| `skill-creator` reference | mattpocock/skills `writing-for-agents` (MIT) | Folded in as `references/writing-for-agents.md` rather than a new skill, since it only applies while writing skills. |

## Repositories evaluated

Type: **S** standalone skill, **W** workflow or skill suite, **F**
framework, **C** CLI or installer, **M** MCP server, **L** library.

### Design and visual

| Repository | Type | Licence | What it is | Verdict |
| --- | --- | --- | --- | --- |
| nextlevelbuilder/ui-ux-pro-max-skill | W + C | MIT | 7 skills (`ui-ux-pro-max`, `design`, `design-system`, `ui-styling`, `brand`, `banner-design`, `slides`); Python search scripts over CSV style data; logo and banner generation calls external image APIs | Not adopted. Generic style catalogue conflicts with our fixed design system; needs Python and API keys. |
| Hmbown/taste | S | None found | Instruction-only judgment and critique skill | Rejected: no licence means no permission to copy. |
| pbakaus/impeccable | W + C | Apache-2.0 | One skill with ~25 sub-commands (shape, critique, audit, polish, harden…); a launcher downloads a binary on first run; copies for 20 agent folders | Ideas only, in `frontend-design`. Not vendored: the downloaded binary is unpinned third-party code, and most commands target new visual worlds. |
| tt-a1i/archify | W + C | Apache-2.0 | `archify` and `archify-pr` diagram skills producing standalone HTML, plus repo-internal review skills | Not adopted: needs its own installer; `diagram-design` covers diagrams with Mermaid. |
| Egonex-AI/Understand-Anything | F (plugin) | MIT | 9 skills around a multi-agent codebase knowledge graph and a web dashboard; installs as an agent plugin | Not adopted: overlaps Graphify, and is one agent's plugin rather than a CLI. |
| cathrynlavery/diagram-design | S | MIT | One 400-line skill for branded SVG/HTML diagrams of 54 kinds, with scripts and assets | Adapted as `diagram-design`, Mermaid-first. |

### Research and utility

| Repository | Type | Licence | What it is | Verdict |
| --- | --- | --- | --- | --- |
| Graphify-Labs/graphify | S + C | Apache-2.0 | `graphify` skill plus the `graphifyy` Python package (0.9.x): tree-sitter knowledge graph, offline for code, model calls for docs | Adapted as `code-graph`, code-only and offline. |
| m8e/graphify | C | MIT (pyproject) | Older copy of the same package (0.1.10), last commit 2026-04-05, no `SKILL.md` in the standard path | Do not use: stale fork of the above. |
| Panniantong/Agent-Reach | C + M | MIT | Read-only content fetcher for social and Chinese platforms; CLI plus optional MCP; logins via the user's browser | Not adopted: no current need; login handling is a security surface. |
| career-ops-hq/career-ops | W | MIT | Job-search agent (CVs, job portals) | Out of scope. |
| headroomlabs-ai/headroom | L | Apache-2.0 | Library and skill for compressing LLM context (tool outputs, logs, history) | Not a process skill. Relevant to the product's agent context handling; consider through `deep-research` and an ADR if PRD needs it. |
| mvanhorn/last30days-skill | S + C | MIT | Recent-events research across social sources; needs up to six API keys | Not adopted: `deep-research` covers research; key handling cost is high. |

### Content and creation

| Repository | Type | Licence | What it is | Verdict |
| --- | --- | --- | --- | --- |
| heygen-com/hyperframes | F + C | Apache-2.0 | HTML-to-video framework; video skills plus registry blocks; Node 22 or later | Out of scope. |
| OpenMontageInc/OpenMontage | F | AGPL-3.0 | Video production pipeline, ~140 skills | Rejected: AGPL conflicts with Apache 2.0 distribution. |
| hugohe3/ppt-master | S + C | MIT | PPTX deck generation with Python | Out of scope. |
| blader/humanizer | S | MIT | Rewrites text to remove AI-writing patterns | Adapted as `humanizer`; patterns vendored unchanged. |
| alirezarezvani/claude-skills | W | MIT | ~500 skills across engineering, marketing, C-level, compliance and more | Not adopted: breadth without depth for our stack; overlaps skills we already have. |
| anthropics/skills | S | Apache-2.0 (a `LICENSE.txt` per skill) | Official examples: `frontend-design`, `webapp-testing`, `mcp-builder`, `doc-coauthoring`, `skill-creator`, document skills | Ideas used in `frontend-design`; `webapp-testing` adapted to Node Playwright. |

### Agent management and optimisation

| Repository | Type | Licence | What it is | Verdict |
| --- | --- | --- | --- | --- |
| mattpocock/skills | W | MIT | ~40 skills: `diagnosing-bugs`, `tdd`, `grilling`, `to-tickets`, `triage`, `codebase-design`, `writing-for-agents`… | Source of `tdd`, `grilling`, `handoff` and the writing-for-agents reference; `diagnosing-bugs` used in `systematic-debugging`. |
| obra/superpowers | W | MIT | 15 skills: brainstorming, plans, TDD, debugging, review, worktrees, verification | Already the source of several project skills (`skill-creator`, `workspace-setup`, `verify-before-done`, `change-review`, `branch-finishing`); `systematic-debugging` added. |
| StarQuant/ponytail-skill | W | MIT | Always-on minimalism mode plus review, audit and debt-ledger skills | Review and audit used in `simplicity-review`; the always-on persona was not. |
| garrytan/gstack | W + C | MIT | ~70 skills plus a Bun-based browser daemon; review, QA, ship, design, retro | Not adopted: overlaps most of our pipeline and needs Bun plus its own browser. |
| bmad-code-org/bmad-method | F + C | MIT | Persona-based agile framework installed with `npx bmad-method` | Already the source of `retrospective`; the framework duplicates our SOP flow. |
| Tibsfox/gsd-skill-creator | F + C | BUSL-1.1 | Large skill-generation framework (~440 skills) | Rejected: Business Source License is not open source. |

## Overlaps

- **Code review:** superpowers, gstack `review`, mattpocock `code-review`,
  bmad `code-review` — already covered by `change-review`.
- **Debugging:** superpowers `systematic-debugging` and mattpocock
  `diagnosing-bugs` — merged into one skill.
- **Over-engineering:** ponytail-review/audit, archify `simplify-codebase`,
  gstack `deslop-shared-libs` — covered by `simplicity-review`.
- **Frontend design:** impeccable, ui-ux-pro-max, Anthropic
  `frontend-design`, gstack `design-*`, taste — one Ingenious skill tied to
  `docs/design/`.
- **Codebase knowledge graphs:** Graphify and Understand-Anything solve the
  same problem; Graphify is the better fit if one is needed (offline for
  code, Apache-2.0, a CLI any agent can call rather than one agent's
  plugin).
- **Diagrams:** archify, diagram-design and gstack `diagram` — covered by `diagram-design`.
- **Planning interviews:** superpowers `brainstorming`, mattpocock
  `grilling`, gstack `office-hours` — `grilling` for settling decisions, `adhd` for generating options.

## Prerequisites the tool-backed skills need

None of these are installed by the skills without the maintainer's yes.

- `webapp-testing`: Chromium for Playwright (`npx playwright install
  chromium`, about 150 MB). Playwright itself is already in `apps/web`.
- `code-graph`: Graphify (`uv tool install graphifyy`, Python 3.11.5 or
  later via `uv`), and `graphify-out/` added to `.gitignore`.
- `diagram-design`: none.

## Security notes

- Prefer skills that are instructions only. Skills that download binaries
  (impeccable), run their own browsers (gstack) or ask for logins
  (Agent-Reach) add code that runs with the agent's permissions.
- Pin every adopted skill to a commit SHA and record it in the skill's
  provenance note, as `skill-creator` requires.
- Skills needing API keys (last30days, ui-ux-pro-max image generation) must
  never have keys written into skill files or commits.
