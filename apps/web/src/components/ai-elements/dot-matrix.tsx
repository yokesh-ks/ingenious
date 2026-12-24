import { type CSSProperties, useEffect, useState } from "react";
import { cn } from "@/lib/utils";

/**
 * DotMatrix: a 5×5 dot indicator with one blink pattern per agent state
 * (PRD Part I §19.2). It inherits `currentColor`; outcome states take their
 * colour from `--dot-matrix-<tone>`, which falls back to the theme tokens.
 */

export const dotMatrixStates = [
  "idle",
  "loading",
  "thinking",
  "streaming",
  "searching",
  "syncing",
  "connecting",
  "waiting",
  "uploading",
  "downloading",
  "listening",
  "speaking",
  "recording",
  "success",
  "error",
  "warning",
  "info",
  "paused",
  "stopped",
  "offline",
] as const;

export type DotMatrixState = (typeof dotMatrixStates)[number];

/** A frame is 5 rows of 5 cells: `#` lit, `.` dark. */
type Frame = readonly [string, string, string, string, string];

interface Pattern {
  frames: readonly Frame[];
  /** Milliseconds each frame shows. */
  interval: number;
  tone?: "success" | "error" | "warning" | "info";
}

const SIZE = 5;
const BLANK: Frame = [".....", ".....", ".....", ".....", "....."];

function frameOf(cells: ReadonlyArray<readonly [number, number]>): Frame {
  const rows = Array.from({ length: SIZE }, () => Array(SIZE).fill("."));
  for (const [r, c] of cells) (rows[r] as string[])[c] = "#";
  return rows.map((row) => row.join("")) as unknown as Frame;
}

/** The 16 cells of the outer ring, clockwise from the top-left corner. */
const RING: ReadonlyArray<readonly [number, number]> = [
  ...[0, 1, 2, 3, 4].map((c) => [0, c] as const),
  ...[1, 2, 3, 4].map((r) => [r, 4] as const),
  ...[3, 2, 1, 0].map((c) => [4, c] as const),
  ...[3, 2, 1].map((r) => [r, 0] as const),
];

const ringRun = (offsets: number[]) =>
  RING.map((_, i) =>
    frameOf(offsets.map((o) => RING[(i + o) % RING.length] as readonly [number, number])),
  );

const column = (c: number, rows: number[]) => rows.map((r) => [r, c] as const);

const PATTERNS: Record<DotMatrixState, Pattern> = {
  idle: { frames: [frameOf([[2, 2]]), BLANK], interval: 1200 },
  loading: { frames: ringRun([0, 1, 2]), interval: 70 },
  thinking: {
    frames: [frameOf([[2, 0]]), frameOf([[2, 2]]), frameOf([[2, 4]]), BLANK],
    interval: 280,
  },
  streaming: {
    frames: [0, 1, 2, 3, 4].map((c) =>
      frameOf([
        [1, c],
        [2, c],
        [3, c],
      ]),
    ),
    interval: 120,
  },
  searching: {
    frames: [0, 1, 2, 3, 4, 3, 2, 1].map((c) => frameOf(column(c, [0, 1, 2, 3, 4]))),
    interval: 110,
  },
  syncing: { frames: ringRun([0, 8]), interval: 90 },
  connecting: {
    frames: [
      frameOf([[2, 2]]),
      frameOf([
        [1, 2],
        [2, 1],
        [2, 3],
        [3, 2],
      ]),
      frameOf(RING),
      BLANK,
    ],
    interval: 260,
  },
  waiting: {
    frames: [
      ["#####", ".###.", "..#..", ".....", "....."],
      [".....", ".....", "..#..", ".###.", "#####"],
    ],
    interval: 700,
  },
  uploading: {
    frames: [4, 3, 2, 1, 0].map((r) =>
      frameOf(
        [
          [r, 2],
          [r + 1, 1],
          [r + 1, 3],
        ].filter(([row]) => (row as number) < SIZE) as [number, number][],
      ),
    ),
    interval: 140,
  },
  downloading: {
    frames: [0, 1, 2, 3, 4].map((r) =>
      frameOf(
        [
          [r, 2],
          [r - 1, 1],
          [r - 1, 3],
        ].filter(([row]) => (row as number) >= 0) as [number, number][],
      ),
    ),
    interval: 140,
  },
  listening: {
    frames: [
      [".....", ".....", "..#..", "#.#.#", "#####"],
      [".....", "..#..", ".##.#", "###.#", "#####"],
      ["..#..", ".##..", "###.#", "#####", "#####"],
      [".....", ".#...", "##..#", "###.#", "#####"],
    ],
    interval: 160,
  },
  speaking: {
    frames: [
      frameOf([[2, 2]]),
      frameOf([
        [1, 1],
        [1, 3],
        [3, 1],
        [3, 3],
        [2, 2],
      ]),
      frameOf([
        [0, 0],
        [0, 4],
        [4, 0],
        [4, 4],
        [1, 1],
        [1, 3],
        [3, 1],
        [3, 3],
      ]),
    ],
    interval: 200,
  },
  recording: {
    frames: [[".....", ".###.", ".###.", ".###.", "....."], BLANK],
    interval: 600,
    tone: "error",
  },
  success: {
    frames: [["....#", "...#.", "#.#..", ".#...", "....."]],
    interval: 0,
    tone: "success",
  },
  error: {
    frames: [["#...#", ".#.#.", "..#..", ".#.#.", "#...#"], BLANK],
    interval: 500,
    tone: "error",
  },
  warning: {
    frames: [["..#..", "..#..", "..#..", ".....", "..#.."], BLANK],
    interval: 650,
    tone: "warning",
  },
  info: {
    frames: [["..#..", ".....", "..#..", "..#..", "..#.."]],
    interval: 0,
    tone: "info",
  },
  paused: { frames: [[".#.#.", ".#.#.", ".#.#.", ".#.#.", ".#.#."]], interval: 0 },
  stopped: { frames: [[".....", ".###.", ".###.", ".###.", "....."]], interval: 0 },
  offline: { frames: [["....#", "...#.", "..#..", ".#...", "#...."]], interval: 0 },
};

const TONE_FALLBACK: Record<NonNullable<Pattern["tone"]>, string> = {
  success: "var(--proof)",
  error: "var(--halt)",
  warning: "var(--gate-ink)",
  info: "var(--up)",
};

/** The frames each state shows, exported for tests and docs. */
export function dotMatrixFrames(state: DotMatrixState): readonly Frame[] {
  return PATTERNS[state].frames;
}

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

function usePrefersReducedMotion(): boolean {
  const [reduced, setReduced] = useState(
    () => typeof window !== "undefined" && window.matchMedia?.(REDUCED_MOTION).matches === true,
  );
  useEffect(() => {
    const query = window.matchMedia?.(REDUCED_MOTION);
    if (!query) return;
    const onChange = () => setReduced(query.matches);
    query.addEventListener?.("change", onChange);
    return () => query.removeEventListener?.("change", onChange);
  }, []);
  return reduced;
}

export interface DotMatrixProps {
  state: DotMatrixState;
  /** What the indicator means, announced to screen readers. Defaults to the state name. */
  label?: string;
  className?: string;
}

export function DotMatrix({ state, label, className }: DotMatrixProps) {
  const pattern = PATTERNS[state];
  const reduced = usePrefersReducedMotion();
  const animated = !reduced && pattern.interval > 0 && pattern.frames.length > 1;
  const [index, setIndex] = useState(0);

  // A new state starts from its first frame; the dots cross-fade between frames.
  // biome-ignore lint/correctness/useExhaustiveDependencies: restart only when the state changes
  useEffect(() => {
    setIndex(0);
  }, [state]);

  useEffect(() => {
    if (!animated) return;
    const timer = window.setInterval(
      () => setIndex((i) => (i + 1) % pattern.frames.length),
      pattern.interval,
    );
    return () => window.clearInterval(timer);
  }, [animated, pattern]);

  const frame = pattern.frames[animated ? index % pattern.frames.length : 0] ?? BLANK;
  const style: CSSProperties | undefined = pattern.tone
    ? { color: `var(--dot-matrix-${pattern.tone}, ${TONE_FALLBACK[pattern.tone]})` }
    : undefined;

  return (
    <span
      role="status"
      aria-label={label ?? state}
      data-state={state}
      className={cn("inline-flex size-4 shrink-0", className)}
      style={style}
    >
      <svg viewBox="0 0 5 5" aria-hidden="true" className="size-full" data-slot="dot-matrix">
        {frame.flatMap((row, r) =>
          [...row].map((cell, c) => (
            <circle
              // biome-ignore lint/suspicious/noArrayIndexKey: cells are a fixed 5×5 grid
              key={`${r}-${c}`}
              cx={c + 0.5}
              cy={r + 0.5}
              r={0.36}
              fill="currentColor"
              data-lit={cell === "#" ? "" : undefined}
              opacity={cell === "#" ? 1 : 0.15}
              className="transition-opacity duration-150 motion-reduce:transition-none"
            />
          )),
        )}
      </svg>
    </span>
  );
}
