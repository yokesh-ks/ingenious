# Roadmap

Index of product work on the [Ingenious board](https://github.com/users/yokesh-ks/projects/34).
Scope comes from [PRD.md](PRD.md); detail lives in the linked issues.

Last synced: 2026-12-16

> **Note — milestones pending:** The five Phase milestones need to be created on
> GitHub (Settings → Milestones) with the titles and exit criteria below, then
> assigned to the open epics.

---

## Phase 0 — Foundation

Exit: `npx ingenious` opens the browser, and a prompt there edits a file and the diff appears (PRD §9)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#62 `npx` starts the server and opens the browser](https://github.com/yokesh-ks/ingenious/issues/62) | §6.2, §8 | yes | #75, #76, #77 | closed |
| [#63 Agent works and streams live in the browser](https://github.com/yokesh-ks/ingenious/issues/63) | §6.1, §6.2 | yes | #78, #79, #80, #81 | closed |
| [#64 Changed files and diff review](https://github.com/yokesh-ks/ingenious/issues/64) | §6.2 | yes | #82, #83 | closed |

---

## Phase 1 — MVP

Exit: A user completes a real coding task end to end — prompt, approvals, review, commit, push — without leaving the browser (PRD §9)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#65 Projects and session list](https://github.com/yokesh-ks/ingenious/issues/65) | §6.2 | yes | #84, #85, #86 | closed |
| [#66 Sessions survive restarts and can be resumed](https://github.com/yokesh-ks/ingenious/issues/66) | §6.1 | yes | #87, #88 | closed |
| [#67 Agent loads project instructions (AGENTS.md)](https://github.com/yokesh-ks/ingenious/issues/67) | §6.1 | yes | #89, #90 | closed |
| [#68 User picks a model and reasoning effort per session](https://github.com/yokesh-ks/ingenious/issues/68) | §6.1 | yes | #91, #92 | closed |
| [#69 Agent runs shell commands and output streams live](https://github.com/yokesh-ks/ingenious/issues/69) | §6.1 | yes | #93, #94 | closed |
| [#70 Agent commands are confined to the project sandbox](https://github.com/yokesh-ks/ingenious/issues/70) | §6.1 | yes | #95, #96, #97, #98 | open |
| [#71 User controls agent autonomy with approval modes](https://github.com/yokesh-ks/ingenious/issues/71) | §6.1, §6.2 | yes | #99, #100, #101 | closed |
| [#72 Workspace panel: file tree, viewer and terminal](https://github.com/yokesh-ks/ingenious/issues/72) | §6.2 | yes | #102, #103 | closed |
| [#73 Git actions: branch, commit and push from the browser](https://github.com/yokesh-ks/ingenious/issues/73) | §6.2 | yes | #104, #105, #106 | closed |
| [#74 Settings: providers, defaults and GitHub connection](https://github.com/yokesh-ks/ingenious/issues/74) | §6.2 | yes | #107, #108, #109 | closed |
| [#124 Support multiple model providers, including NVIDIA, with no default configured](https://github.com/yokesh-ks/ingenious/issues/124) | §6.1, §6.2, §11 | yes | #129, #130, #131, #132, #133 | open |

---

## Phase 2 — v1.0

Exit: The team uses Ingenious daily to build Ingenious (PRD §9)

No epics yet. P1 features from PRD §6.1 and §6.2 are planned here after Phase 1 ships.

---

## Phase 3 — Board

Exit: Several tasks run in parallel in isolated worktrees and end as merged PRs (PRD §9)

No epics yet. Scope from PRD §6.3.

---

## Ingenious 2.0

Epic: [#399 Ingenious 2.0](https://github.com/yokesh-ks/ingenious/issues/399), built on the `epic/ingenious-2.0` branch.
Exit: every PRD 2.0 (Part I) section has shipped or has an open story (PRD §1 to §22)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#400 Ingenious 2.0 has a PRD, principles and process that allow its new surfaces](https://github.com/yokesh-ks/ingenious/issues/400) | §1, §2, §5, §22, §23 | yes | #420, #421, #422, #423 | open |
| [#401 Every capability ships as a versioned package that the ingenious CLI installs and verifies](https://github.com/yokesh-ks/ingenious/issues/401) | §1.2, §4 | yes | #424 to #432 | open |
| [#402 The workbench opens on a nine-feature SideRail with an Activity Inbox, Focus Mode and command palette](https://github.com/yokesh-ks/ingenious/issues/402) | §6 | yes | #433 to #438 | open |
| [#403 Agent interfaces are built from ai-elements patterns and the DotMatrix indicator](https://github.com/yokesh-ks/ingenious/issues/403) | §19 | yes | #439 to #446 | open |
| [#404 Scheduled tasks run on the host with seven timing kinds, delivery targets and receipts](https://github.com/yokesh-ks/ingenious/issues/404) | §10 | yes | #447 to #452 | open |
| [#405 Sessions publish live, versioned, self-contained Artifacts that the user manages on one screen](https://github.com/yokesh-ks/ingenious/issues/405) | §11 | yes | #453 to #460 | open |
| [#406 Chat is a private answering engine with projects, waypoints and a scratchpad](https://github.com/yokesh-ks/ingenious/issues/406) | §7 | yes | #461, #462, #463, #464, #465, #466, #467, #468, #469, #470, #471, #472, #473, #474, #475, #476, #477, #478, #479, #480, #481, #482, #614 | open |
| [#407 Work is a personal workspace of work items, repositories and an embedded IDE](https://github.com/yokesh-ks/ingenious/issues/407) | §8.1 | yes | #483 to #502 | open |
| [#408 Work sessions have plan and build modes, checkpoints, codebase intelligence and a safe WebFetch](https://github.com/yokesh-ks/ingenious/issues/408) | §5, §8.2 to §8.5 | yes | #503 to #517 | open |
| [#409 Bots are local-first AI teammates with skills, connectors, channels and memory](https://github.com/yokesh-ks/ingenious/issues/409) | §9 | yes | #518 to #535 | open |
| [#410 Reviewer reviews the developer's pull requests automatically](https://github.com/yokesh-ks/ingenious/issues/410) | §12 | yes | #536 to #544 | open |
| [#411 Security Hub scans, triages and fixes findings with a Security Bot](https://github.com/yokesh-ks/ingenious/issues/411) | §13 | yes | #545 to #553 | open |
| [#412 Usage tracks AI subscriptions and spend with budget guardrails](https://github.com/yokesh-ks/ingenious/issues/412) | §14 | yes | #554 to #561 | open |
| [#413 Settings covers pairing, remote control, rules and memory, backup and secrets](https://github.com/yokesh-ks/ingenious/issues/413) | §15 | yes | #562 to #572 | open |
| [#414 A host daemon and a desktop shell run Ingenious without a terminal](https://github.com/yokesh-ks/ingenious/issues/414) | §2, §5, §22 | yes | #573 to #578 | open |
| [#415 A Chrome extension brings Ingenious into the browser](https://github.com/yokesh-ks/ingenious/issues/415) | §16 | yes | #579 to #584 | open |
| [#416 An Android app is a paired remote for the host](https://github.com/yokesh-ks/ingenious/issues/416) | §17 | yes | #585 to #596 | open |
| [#417 A marketing website explains and distributes Ingenious](https://github.com/yokesh-ks/ingenious/issues/417) | §18 | yes | #597 to #601 | open |
| [#418 Reusable agent-ui packages power every client](https://github.com/yokesh-ks/ingenious/issues/418) | §20 | yes | #602 to #607 | open |
| [#419 Onboarding and playbooks get a new user productive fast](https://github.com/yokesh-ks/ingenious/issues/419) | §21 | yes | #608 to #613 | open |

---

## Build order

```
Phase 0:  #62 → #63 → #64

Phase 1 dependencies:  #64 → #65 → #66, #67, #68, #72, #73, #74   (in parallel after #65)
          #63 → #69 → #70 → #71
          #65 → #71
          #65 + #71 → #73
          #74 → #124:  #129 → #130 → #131 → #132 → #133

Ingenious 2.0:  #400 → #401, #402, #403 → every other 2.0 epic
          #402 + #403 → #406 Chat, #407 Work → #408 Work sessions
          #401 + #414 host daemon → #415 extension, #416 Android
```

## Stale

None.
