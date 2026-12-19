# 0027. Draw document previews on the host with hayro and calamine

- **Status:** Proposed
- **Date:** 2026-12-16
- **PRD:** §6.2 Workspace panel (File tab), Pure-Rust UI addendum §3
- **Supersedes:** 0015
- **Related:** 0025

## Context

ADR 0015 showed PDFs with `pdfjs-dist`, spreadsheets with FortuneSheet and
a group of JavaScript parsers, and Word and PowerPoint files as PDFs made
by a Node helper. The Pure-Rust UI addendum (ADR 0025) removes JavaScript
application code from the shipped desktop and web app, and says the host
owns execution while the interface only presents. The file tab still has
to show PDFs, office files and spreadsheets as readable documents, with
paging and zoom for pages and a table for sheets (issue #630).

## Decision

- **The host draws PDF pages.** `GET …/file/pdf?path=` returns the page
  count and each page's size in points, and `GET …/file/pdf/page?path=
  &page=&scale=` returns one page as a PNG. Pages are drawn by `hayro`, a
  PDF renderer written in Rust (Apache-2.0 or MIT), on a blocking thread.
  The zoom is held between 0.25 and 4, and lowered further so a page's
  longest side stays under 4,096 pixels.
- **Office files go through the same routes.** With `office=true`, the
  host first converts the file with the existing converter and its cache,
  then serves the result as pages. The list of fonts the conversion
  lacked travels with the page list, so the interface can say the pages
  may look different.
- **The host reads spreadsheets.** `GET …/file/table?path=&sheet=` returns
  every sheet's name and one sheet's cells as text. CSV and TSV files are
  read with the `csv` crate; `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods`
  with `calamine` (MIT). At most 5,000 rows and 200 columns are sent, and
  the response says when more were left out.
- **The interface only shows.** The Dioxus file tab shows a page picture
  sized from the page list, with page and zoom buttons, and a table in a
  virtualized list with one tab per sheet. It asks for pages at twice the
  shown zoom so they stay sharp on dense screens.
- **Failures have codes.** An unreadable PDF or workbook answers with
  `pdf_unreadable` or `table_unreadable`, which the interface translates.

## Alternatives considered

- **Keep PDF.js through a script tag.** It would work in the webview, but
  it is JavaScript application code in the shipped app, which ADR 0025
  rules out, and paging and zoom would still be JavaScript.
- **`pdfium-render`.** PDFium draws more PDFs faithfully, but it is a C++
  library that has to be downloaded or bundled per platform, which the
  launcher and the web build would both have to carry.
- **The browser's own PDF viewer in a frame.** It cannot be zoomed or
  paged by our controls, is missing in some webviews, and does nothing for
  spreadsheets.
- **Parse spreadsheets in WebAssembly.** `calamine` would compile to the
  browser, but every workbook would then be sent whole to the interface,
  and the desktop and web builds would both grow.

## Consequences

- No PDF or spreadsheet engine ships in the interface; the WebAssembly
  build stays smaller, and the desktop and web show the same pictures.
- Page text cannot be selected or searched yet, since pages arrive as
  pictures. A later change can add a text layer from `hayro`'s
  interpreter.
- Each page view and zoom change is a request to the host, and a large
  PDF is read again for each page. A cache of parsed documents can be
  added if that proves slow.
- `hayro` draws less of the PDF format than PDF.js; unusual files may show
  missing parts. Formulas show their last saved value, and cell styles,
  merged cells and charts are not shown.
- Office conversion still uses the Node helper from ADR 0015 on the host
  when Ingenious is started with `npx ingenious`; without it, office files
  say previews are unavailable. Replacing that helper is separate work.
