# Roadmap

Index of product work on the [Ingenious board](https://github.com/users/yokesh-ks/projects/34).
Scope comes from [PRD.md](PRD.md); detail lives in the linked issues.

Last synced: 2026-12-17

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
| [#171 Composer file mentions, model choice and reasoning effort](https://github.com/yokesh-ks/ingenious/issues/171) | §6.2 | yes | #186, #187, #188 | closed |
| [#172 Settings defaults for providers, sandbox rules and reasoning effort](https://github.com/yokesh-ks/ingenious/issues/172) | §6.1, §6.2 | yes | #189, #190, #191, #192 | closed |
| [#173 Session view reporting of tool calls and replies](https://github.com/yokesh-ks/ingenious/issues/173) | §6.2 | yes | #193, #194, #195, #196 | closed |

---

## Phase 2 — v1.0

Exit: The team uses Ingenious daily to build Ingenious (PRD §9)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#174 The agent extends with MCP servers and plugins](https://github.com/yokesh-ks/ingenious/issues/174) | §6.1, §6.2 | yes | #197, #198, #199, #200 | closed |
| [#175 The agent takes an image or a file](https://github.com/yokesh-ks/ingenious/issues/175) | §6.1 | yes | #201, #202 | open |
| [#176 The agent keeps working in a long session](https://github.com/yokesh-ks/ingenious/issues/176) | §6.1 | yes | #203, #204 | closed |
| [#177 The command palette covers the agent's work](https://github.com/yokesh-ks/ingenious/issues/177) | §6.1, §6.2 | yes | #205, #206, #207, #208, #209 | closed |
| [#178 The agent hands a job to a helper agent](https://github.com/yokesh-ks/ingenious/issues/178) | §6.1 | yes | #210, #211, #212 | closed |
| [#179 A first run leads to a first task](https://github.com/yokesh-ks/ingenious/issues/179) | §6.2 | yes | #213, #214, #215 | open |
| [#180 A finished task reaches a pull request](https://github.com/yokesh-ks/ingenious/issues/180) | §6.2 | yes | #216, #217 | closed |
| [#181 `ingenious exec` runs a task without the UI](https://github.com/yokesh-ks/ingenious/issues/181) | §6.1 | yes | #218, #219 | closed |
| [#185 The browser notifies the user](https://github.com/yokesh-ks/ingenious/issues/185) | §6.2 | yes | #229, #230, #231 | closed |
| [#239 User picks the agent for a session](https://github.com/yokesh-ks/ingenious/issues/239) | §6.2 | yes | #232, #233 | closed |
| [#241 Settings gains the remaining pages](https://github.com/yokesh-ks/ingenious/issues/241) | §6.2 | yes | #236, #237, #238 | closed |

---

## Phase 3 — Board

Exit: Several tasks run in parallel in isolated worktrees and end as merged PRs (PRD §9)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#240 A session runs in its own worktree](https://github.com/yokesh-ks/ingenious/issues/240) | §6.2, §6.3 | yes | #234, #235 | closed |

---

## Phase 4 — Cloud

Exit: A team shares projects and boards across machines (PRD §9)

| Epic | PRD | Refined | Stories | State |
| --- | --- | --- | --- | --- |
| [#182 A session can be shared and run remotely](https://github.com/yokesh-ks/ingenious/issues/182) | §6.2 | yes | #220, #221, #222 | closed |
| [#183 The agent runs hooks around tool calls](https://github.com/yokesh-ks/ingenious/issues/183) | §6.1 | yes | #224 | closed |
| [#184 The UI is translated](https://github.com/yokesh-ks/ingenious/issues/184) | §6.2 | yes | #225, #226, #227, #228 | closed |

---

## Build order

```
Phase 0:  #62 → #63 → #64

Phase 1 dependencies:  #64 → #65 → #66, #67, #68, #72, #73, #74   (in parallel after #65)
          #63 → #69 → #70 → #71
          #65 → #71
          #65 + #71 → #73
          #74 → #124:  #129 → #130 → #131 → #132 → #133
```

## Stale

Flagged `stale` (no activity for a long time; confirm they still matter or close them):

- [#175 The agent takes an image or a file](https://github.com/yokesh-ks/ingenious/issues/175)
- [#179 A first run leads to a first task](https://github.com/yokesh-ks/ingenious/issues/179)
