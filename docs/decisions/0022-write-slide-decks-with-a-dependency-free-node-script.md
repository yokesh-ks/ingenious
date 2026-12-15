# 0022. Write slide decks with a dependency-free Node script

- **Status:** Proposed
- **Date:** 2026-12-15
- **PRD:** §6.1 Skills, §6.2 Workspace panel

## Context

PRD §6.1 Skills: Ingenious ships built-in skills that write documents with
scripts run in the sandbox, and the file tab's viewers show the results.
Story #284 makes the slide deck first: asked for a presentation, the agent
writes a `.pptx` that opens in the file tab. Built-in skills ship in the
launcher package (`skills/builtin/`), which the server is pointed at with
`--builtin-skills-dir`.

The script needs a runtime the user already has. The launcher runs on
Node.js, so Node is always present where Ingenious is started with
`npx ingenious`; Python is not. A library to write PowerPoint files would
be a new dependency (Principle VIII), installed into the package and
recorded in `NOTICE`, and the skill's script would have to find it from
inside the agent's sandbox.

## Decision

The slide-deck skill's script, `build-deck.mjs`, uses Node's own modules
only. It reads a JSON outline (a title slide, then content slides with
bullets, sub-bullets and speaker notes) and writes the Office Open XML parts
of a 16:9 deck itself: one slide master with a title and a content layout,
a theme, a notes master and a notes page per slide. It packs them into the
ZIP container with `zlib`'s raw deflate and its own CRC-32.

A small POSIX `sh` wrapper, `build-deck.sh`, finds Node (the launcher's
`INGENIOUS_NODE`, then `node` on `PATH`), checks it is version 18 or later,
and otherwise prints how to install Node and exits with code 127, which the
skill's instructions tell the agent to pass on to the user.

## Alternatives considered

### A Node library for PowerPoint files

- Pros: richer layouts, charts and images with less code of our own.
- Cons: a new npm dependency in the launcher package, its licence in
  `NOTICE`, and a module path the sandboxed script must resolve.
- Rejected because: Principle VIII; a text-and-notes deck needs only a few
  fixed XML parts.

### A Python library

- Pros: mature and widely used for PowerPoint files.
- Cons: Python and the library are not guaranteed on the user's computer,
  and installing them is not the agent's to do.
- Rejected because: the launcher already guarantees Node.

### An HTML deck

- Pros: no packaging format to write.
- Cons: not a `.pptx`; the story asks for a file that opens as a
  PowerPoint deck.
- Rejected because: it does not meet the story.

## Consequences

- The deck has one plain theme and text slides only; images, charts and
  other layouts need more XML parts written by hand, or a later decision to
  take a library.
- The script has no install step and works offline.
- The XML follows ECMA-376 by hand, so it is checked by the script's tests
  (`packages/launcher/test/slide-deck.test.mjs`) and, where LibreOffice is
  installed, by converting a deck to PDF as the file tab does.
