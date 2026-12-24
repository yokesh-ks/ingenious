import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./vite.config";

/** The performance benchmark (#772): `npm run perf`. Kept out of `npm test` so timing never makes the suite flaky. */
const config = mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      // One file at a time, so the timings are not shared with other work.
      fileParallelism: false,
      testTimeout: 60_000,
    },
  }),
);
// mergeConfig joins lists, and only the benchmark should run here.
config.test.include = ["bench/**/*.perf.tsx"];
export default config;
