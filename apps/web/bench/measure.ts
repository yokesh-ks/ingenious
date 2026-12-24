import { appendFileSync, mkdirSync } from "node:fs";
import path from "node:path";

const OUT = path.resolve(import.meta.dirname, "results");

/** Times `run`, best of `rounds`, so one slow round (a garbage collection) does not count. */
export async function time(run: () => unknown | Promise<unknown>, rounds = 3): Promise<number> {
  let best = Number.POSITIVE_INFINITY;
  for (let i = 0; i < rounds; i++) {
    const start = performance.now();
    // oxlint-disable-next-line no-await-in-loop -- rounds must not overlap
    await run();
    best = Math.min(best, performance.now() - start);
  }
  return Math.round(best * 10) / 10;
}

/** Adds one line to bench/results/latest.tsv: what was measured, the result and its limit. */
export function record(name: string, value: number, limit: number, unit = "ms"): void {
  mkdirSync(OUT, { recursive: true });
  appendFileSync(path.join(OUT, "latest.tsv"), `${name}\t${value}\t${limit}\t${unit}\n`);
}
