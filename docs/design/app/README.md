# Ingenious app design (React UI)

The design direction for the React desktop and web app (Epic #731,
ADR [0035](../../decisions/0035-build-desktop-and-web-from-one-react-ui-on-shadcn-and-tanstack.md)).
Tokens are in [`tokens.css`](tokens.css) and [`tokens.json`](tokens.json);
[`preview.html`](preview.html) shows the shell, a Chat session and a table
screen in light and dark. The website and Android keep
[`../tokens.css`](../tokens.css) until they choose to move. Voice and copy
rules stay as in [`../README.md`](../README.md).

## What the app is for

One person at a desk directs several agents for hours. The screen's job
is to show, at a glance, which agents are working, which are waiting for
a decision and which are done, and to make the decision quick. Everything
else stays quiet.

## The one memorable thing: the live matrix

Every agent run carries the 5×5 `DotMatrix` (PRD §19.2) beside its name:
in the rail, in session lists, in tab titles and in the inbox. Its blink
pattern says what the agent is doing (thinking, streaming, searching,
waiting) before any text is read. Nothing else on screen moves on its
own. The matrix is the only place the app animates without being asked.

## Colour reports one fact each

The interface is graphite on cool slate. Colour appears only when it
says something:

| Token | Fact it reports |
| --- | --- |
| `cobalt` | Your selection, focus and the primary action on a screen |
| `live` (amber) | An agent is working right now |
| `decide` (violet) | Something is waiting for you |
| `done` (green) | Finished and checked |
| `fault` (red) | Failed or stopped |

Status always carries a word or icon as well as colour. `decide` is
violet, not yellow, so "needs you" never reads as a warning; amber is
kept for live work.

Each run row and transcript turn has a 3px status edge on its left in
the colour of its state, like a strip on a controller's board. A list of
sessions reads as a column of edges before it reads as text.

## Type

- **Instrument Sans** (variable, OFL) for the interface and prose. 14px
  body, 13px rows, 16px transcript prose at 1.65 line height and a
  measure under 76 characters.
- **IBM Plex Mono** for code, terminals, diffs, paths and hashes only,
  never for labels.
- Noto Sans Tamil, Devanagari and the other Noto families fill scripts
  Instrument Sans lacks.

Labels are sentence case. Titles are 20px medium; there is no display
face and no all-caps.

## Layout

```
┌────┬────────────┬──────────────────────────────┬─────────────┐
│rail│ list       │ top bar: place · palette · bell│             │
│    │ sessions,  ├──────────────────────────────┤ side panel  │
│ 9  │ items,     │ main: transcript, board or   │ files,      │
│    │ filters    │ table                        │ changes,    │
│    │            │                              │ terminal    │
│    │            │ composer                     │             │
└────┴────────────┴──────────────────────────────┴─────────────┘
```

- The rail is 64px, dark in both themes, with the nine features as icon
  and short name. It collapses to icons, and Focus Mode hides it.
- The list pane (288px) and the side panel (420px) resize and remember
  their width; below 1024px they become sheets.
- Content is left aligned. Tables fill the width; prose keeps its
  measure.

## Edges and depth

Corners grow with the size of the thing: 4px tags, 6px controls, 10px
panels, 14px dialogs. Panels are separated by a 1px `line`, not by
shadows. Only overlays (menus, popovers, dialogs, the palette) cast
`shadow-overlay`.

## Motion

120ms for hover and focus, 200ms for panels and sheets, eased out. The
matrix animates; nothing else moves on load. All of it stops under
`prefers-reduced-motion`, where the matrix shows a still frame of its
state.

## States

Hover moves a surface one step towards `surface-sunken`. Focus is a 2px
`cobalt` ring with a 2px offset on every focusable element. Empty screens
say what to do next with one action. Errors say what happened and how to
fix it.

## Density

Rows are 32px by default and 28px in Compact (Settings). Tables use the
shared data table with sticky headers, so a long list never loses its
column names.
