# Performance

The React UI keeps to the performance rules in PRD §5.1 and §22: nothing
talks to the host while a screen renders, long lists draw only the rows in
view, and streamed and terminal output is batched once a frame.

## How it is checked

- `npm run perf` times the three heaviest views under jsdom and fails when
  one passes its limit. The limits live in `bench/limits.ts`, and each run
  writes its results to `bench/results/latest.tsv`.
- `src/test/no-render-io.test.ts`, part of `npm test`, fails when a
  component or hook calls the host, `fetch` or a socket straight from its
  body instead of from a query, mutation, effect or handler.
- Oxlint's `no-restricted-globals` rule keeps `fetch`, `WebSocket`,
  `EventSource` and `XMLHttpRequest` inside `src/host`.

`scripts/check-web.sh` runs all three, so the `web` CI job does too.

## Latest results

Measured on December 24, 2026, on the development container, best of three
rounds. jsdom is slower than a browser, so the limits leave room for a busy
CI runner.

| Measurement                                     | Result  | Limit    |
| ----------------------------------------------- | ------- | -------- |
| Transcript: fold 10,000 items from their events | 4.6 ms  | 1,000 ms |
| Transcript: first draw of 10,000 items          | 38.5 ms | 1,000 ms |
| Transcript: rows in the page                    | 23      | 80       |
| Transcript: one more streamed item              | 12.3 ms | 150 ms   |
| File tree: build 20,000 rows                    | 8.6 ms  | 300 ms   |
| File tree: first draw of 20,000 rows            | 62 ms   | 1,000 ms |
| File tree: rows in the page                     | 37      | 80       |
| Terminal: gather and write 10,000 lines         | 2 ms    | 200 ms   |
| Terminal: writes per frame while flooding       | 1       | 1        |
