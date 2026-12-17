# 0029. Render chat maths as MathML with math-core

- **Status:** Proposed
- **Date:** 2026-12-17
- **PRD:** §7 Chat, §5.1 Shared Pure-Rust UI
- **Related:** 0013, 0025

## Context

Answers about maths, physics or algorithms often hold LaTeX between `$`
and `$$`. Issue #463 asks for it to show as maths, for code to keep its
dollar signs, and for maths that cannot be drawn to show its source. The
Markdown renderer (ADR 0013, rebuilt in Rust in #623) builds elements and
never puts message text into the page as HTML. ADR 0025 rules out
JavaScript application code, so KaTeX and MathJax cannot be used.

## Decision

- **pulldown-cmark finds the maths.** `ENABLE_MATH` reads `$..$` and
  `$$..$$`; code spans and fenced code are never read as maths, and an
  amount like `$5 or $10` stays text because a closing `$` may not follow
  a space.
- **`math-core` (MIT) turns LaTeX into MathML Core** while the message is
  parsed, on the device. Browsers and the desktop webviews draw MathML
  Core themselves, with no script or font download.
- **The MathML is checked before it goes in the page.** Only MathML
  elements are allowed, attributes may not be event handlers or addresses,
  and the only styles allowed are colours. Anything else, and LaTeX the
  converter refuses, shows as its source text in a code span.
- **Display maths is a centred block** that scrolls sideways when wide;
  inline maths sits in the line. Both use the system's maths font.

## Alternatives considered

- **Show the LaTeX as code.** Simplest, and what the renderer did, but it
  does not meet #463.
- **KaTeX or MathJax.** The usual choice, but both are JavaScript in the
  shipped app, which ADR 0025 rules out.
- **`latex2mathml` or `pulldown-latex`.** Both convert LaTeX to MathML
  in Rust. `math-core` was chosen because it aims at MathML Core, the
  part of MathML that browsers implement, avoids CSS and script, and
  keeps its WebAssembly size in mind; it also returns an error for
  commands it does not know, which gives the source-text fallback.

## Consequences

- The WebAssembly build grows by the converter and its symbol tables.
- Commands math-core does not know yet show as source text rather than
  as maths. `\href`, `\style` and similar commands are refused.
- Equations are not numbered across a message, since each is converted on
  its own; `\label` and `\tag` work only within one display block.
