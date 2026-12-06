---
name: diagram-design
description: Use when a document or PR would be clearer with a diagram, such as an architecture, data-flow, sequence, state, entity-relationship or flowchart view in docs/PRD.md, an ADR, a pdd design, a PR walkthrough, a retrospective or docs/process. Triggers include "draw a diagram", "diagram this", "show the flow", "sequence diagram for", "add an architecture diagram", "visualise how X talks to Y", and fixing a diagram that is cluttered or wrong.
license: MIT
---

# Diagram design

Draw diagrams that teach one thing at a glance and stay correct as the
code changes. The default is a Mermaid block in Markdown: GitHub renders
it, `docs/PRD.md` §8 already uses it, it diffs as text, and it needs no
tool. A standalone SVG is the exception, for when Mermaid cannot express
the picture.

The best move is usually deletion: a diagram is done when nothing more
can be removed, not when everything has been added.

## When not to use it

- A list of things: use a table or bullets.
- A before-and-after of attributes: use a table.
- One box and one arrow: write the sentence.
- Screens and UI: use `frontend-design`.

Before drawing, ask: would the reader learn more from this than from a
good paragraph? If not, write the paragraph.

## Workflow

### 1. Decide what the diagram must teach

Write one sentence: "After seeing this, the reader knows that …". Read the
source of truth first (code, PRD, ADR) so every node and edge is real.
For codebase structure, `code-graph` can find the real connections; cite
the files you used.

### 2. Pick the type

| The reader needs to see | Mermaid type |
| --- | --- |
| Parts and what talks to what | `flowchart` (architecture) |
| A request over time between parts | `sequenceDiagram` |
| A thing moving through states | `stateDiagram-v2` |
| Stored data and its relations | `erDiagram` |
| A decision process | `flowchart` with diamond nodes |
| Work over time | `gantt` or `timeline` |
| Branch and merge history | `gitGraph` |

### 3. Draft, then cut

- **Every node is a distinct idea.** Two nodes that always travel together
  are one node.
- **Every edge carries information.** If layout already shows the
  relationship, remove the line.
- **Budget:** about 9 nodes. Above that it is probably two diagrams, each
  with its own sentence from step 1.
- **One focal point.** Highlight at most two nodes or one path, the ones
  the sentence is about (`classDef focus` in Mermaid; in a
  `sequenceDiagram`, which has no classes, wrap the key messages in one
  `rect rgba(127,127,127,0.15)` block, a neutral tint that reads in both
  themes). Highlighting five erases the signal.
- **Labels:** node names are the names used in the code or PRD (crate,
  component, endpoint), not invented ones. Edge labels are short verbs
  ("sends", "reads"), one to three words.
- **Direction:** pick one (`LR` for flows, `TB` for layers) and keep it.

### 4. Write it

````markdown
```mermaid
flowchart LR
    Web[Web UI] -->|REST + WS| API[ingenious-server]
    API --> Agent[agent crate]
    Agent -->|tool calls| Sandbox[OS sandbox]
    classDef focus stroke-width:3px
    class Sandbox focus
```
````

Put a one-line caption under it stating the sentence from step 1, and the
source it was drawn from (file paths, PRD section or ADR).

Do not set colours in Mermaid: GitHub themes it for light and dark, and
hard-coded fills break one of the two.

### 5. Check it renders

Mermaid errors show only when rendered. Check the block in a Mermaid
renderer (for example by previewing the Markdown on GitHub, or with
`webapp-testing` on a local preview), or ask the maintainer to look. Say
which you did.

### 6. Standalone SVG (exception)

Only when Mermaid cannot express the picture (precise layout, many
crossings, a figure for a page). Then hand-write SVG in
`docs/design/` or beside the document, and:

- use the colour and type tokens from `docs/design/tokens.css`; colour is
  evidence there too, so status colours only for status;
- route connectors at right angles with rounded elbows, never diagonals,
  and never through a box that is not an endpoint;
- give each edge label a gap from its line, and give parallel routes at
  least 12 px of separation;
- add `<title>` and `<desc>` for screen readers.

## Outputs

- A Mermaid block, with its caption, in the document that needs it.
- Rarely, an `.svg` file next to that document.

## Red flags

- A node or edge that is not in the code, PRD or ADR.
- More than about 9 nodes, or more than two highlighted.
- Colours hard-coded in Mermaid.
- A diagram with no caption saying what it teaches.
- Saying it renders without having checked.

## Provenance

Adapted from `diagram-design` in https://github.com/cathrynlavery/diagram-design,
path `skills/diagram-design/`, commit
`d493a68c765801dc4dd656f023d30534df41f51a`, MIT License, Copyright (c) 2025
Cathryn Lavery. See `LICENSE`. Ingenious kept the deletion philosophy, the
"would a paragraph do" test, the node budget, the focal rule and the
connector rules. It replaced the 54-type HTML/SVG system, style-guide
onboarding and scripts with Mermaid-first Markdown, and points SVG work at
the `docs/design/` tokens.
