/**
 * The agreed limits for the React UI's performance rules (PRD §5.1, §22),
 * in milliseconds on a CI runner under jsdom, which is slower than a
 * browser. `npm run perf` fails when a measurement passes its limit, and
 * PERFORMANCE.md records the latest results against these numbers.
 */
export const LIMITS = {
  /** 10,000 transcript items folded from their events. */
  transcriptReduce: 1000,
  /** The first draw of a 10,000-item transcript. */
  transcriptFirstDraw: 1000,
  /** One more streamed item on a 10,000-item transcript. */
  transcriptAppend: 150,
  /** Rows a virtual list may put in the page, whatever its length. */
  drawnRows: 80,
  /** 20,000 file-tree rows built from their folder listings. */
  treeFlatten: 300,
  /** The first draw of a 20,000-row file tree. */
  treeFirstDraw: 1000,
  /** 10,000 lines of terminal output gathered and written. */
  terminalFlood: 200,
  /** Writes per frame while a terminal floods. */
  terminalWritesPerFrame: 1,
} as const;
