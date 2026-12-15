---
name: webapp-testing
description: Use when the running Ingenious web UI must be checked in a real browser, such as looking at a screen after a UI change, screenshotting it in light and dark themes or at narrow widths, reproducing a UI bug, checking console errors, or driving a click-through flow end to end. Triggers include "check it in the browser", "take a screenshot", "does the page load", "test the UI end to end", "look at the rendered result" and "the button does nothing".
license: Apache-2.0
compatibility: Requires Node.js with npm (Playwright via npx playwright install) and Rust (cargo).
metadata:
  context: fork

---

# Web app testing

Drive the real web UI with Playwright to see what a person would see.
Unit and component tests (Vitest and Testing Library in `__tests__/`)
check behaviour but cannot see colour, contrast, overflow, layout or a
broken network call; this skill covers that gap.

Playwright is already a dev dependency of `apps/web` (it powers Vitest's
browser mode), so this adds no dependency. Use the Node API from inside
`apps/web`; do not install the Python package.

## When not to use it

- Behaviour a component test can check: write it in `__tests__/` (`tdd`).
- Reviewing UI code without running it: `web-design-guidelines`.
- Sites other than the local Ingenious UI.

## Workflow

### 1. Check the browser is installed

```bash
cd apps/web && npx playwright install --dry-run chromium
```

If Chromium is missing, ask the maintainer before running
`npx playwright install chromium`: it downloads about 150 MB.

### 2. Start the app

The Vite dev server proxies `/api` and `/ws` to the Rust server on
`127.0.0.1:3000` (`apps/web/vite.config.ts`). For screens that need data,
start both, each in the background:

```bash
cd server && cargo run -p ingenious-server
cd apps/web && npm run dev
```

For screens that render without data, `npm run dev` alone is enough. Wait
until `http://localhost:5173/` answers before driving it. Stop both servers
when finished.

### 3. Look first, then act

Take screenshots before writing any interaction, so selectors come from
what rendered, not from guesses:

```bash
cd apps/web && node ../../.agents/skills/webapp-testing/scripts/snapshot.mjs \
  --url http://localhost:5173/ --out ../../output/scratchpad/ui
```

It saves `light-<width>.png` and `dark-<width>.png` at 1440, 1024 and 420
px, and exits non-zero if the page logged console errors or a request
failed. Open the images and look at them. Run it with no arguments to see
its options.

### 4. Script the flow

For a click-through, write a throwaway script in
`output/scratchpad/<project>/` (Git-ignored) and run it from `apps/web`:

```js
import { chromium } from "playwright";
const browser = await chromium.launch({ headless: true });
const page = await browser.newPage();
await page.goto("http://localhost:5173/", { waitUntil: "networkidle" });
await page.getByRole("button", { name: "New session" }).click();
await page.getByRole("textbox").fill("List the project files");
await page.screenshot({ path: "../../output/scratchpad/ui/after-send.png" });
await browser.close();
```

- Wait for `networkidle` or a specific element before reading the page;
  the SPA renders after its scripts run.
- Prefer `getByRole` and `getByText` locators, which also check that
  controls have accessible names.
- Keep headless Chromium.

### 5. Report

State what you opened, at which widths and themes, what you saw, and the
console or network problems found, with the screenshot paths. A test that
should stay becomes a component test in `__tests__/`, or a proposal for an
end-to-end suite (that would be a new CI job: ask first, Principle VIII).

## Outputs

- Screenshots and scripts under `output/scratchpad/` (Git-ignored).

## Red flags

- Writing selectors before looking at a screenshot.
- Saying the UI looks right without having opened the images.
- Leaving dev servers running.
- Committing scripts or screenshots, or adding Playwright tests to CI
  without an issue.

## Provenance

Adapted from `webapp-testing` in https://github.com/anthropics/skills, path
`skills/webapp-testing/`, commit `c82f95bc9d46711013adb11f692bcd915f559ce0`,
Apache License 2.0. See `LICENSE`. Ingenious kept the look-then-act
approach, waiting for `networkidle` and headless Chromium. It replaced the
Python scripts with the Node Playwright already in `apps/web`, wrote a new
`scripts/snapshot.mjs` for theme and width screenshots, and added the
Ingenious dev-server setup.
