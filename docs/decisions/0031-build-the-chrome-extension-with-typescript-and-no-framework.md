# 0031. Build the Chrome extension with TypeScript and no framework

- **Status:** Proposed
- **Date:** 2026-12-17
- **PRD:** §5.1 Stacks, §16 Chrome Extension
- **Related:** 0024, 0025, 0026

## Context

The PRD leaves the Chrome extension's stack to an ADR. Issue #579 asks
for a Manifest V3 extension in `apps/extension/` with a side panel, built
with the web toolchain into a folder Chrome loads unpacked, with lint and
tests in CI. Later stories add pairing with the host (#580), chat in the
side panel (#581), page capture (#582), browser actions with approval
(#583), packaging (#584) and strings from the shared catalogue (#654).

Most of an extension is glue around Chrome's own APIs: a service worker,
content scripts, messages between them and a small panel. The desktop and
web app is Rust and Dioxus (ADR 0025), with no React or TypeScript in it;
that rule is about the shared app, not about surfaces whose platform has
its own language, like Android (Kotlin). The JS agent SDK
(`packages/agent-sdk-js`, #659) already uses TypeScript compiled by `tsc`,
with Node's own test runner.

## Decision

- **TypeScript, compiled by `tsc` alone.** Chrome runs ES modules in an
  extension's service worker and pages, so no bundler is needed: `tsc`
  writes one JavaScript file per source file, and `npm run build` copies
  them with the manifest and the HTML and CSS into `dist/`.
- **No framework and no runtime dependencies.** The panel is plain DOM
  code. The only development dependency is `typescript`, at the version
  the agent SDK pins. Chrome's API is described by a short declaration
  file in the extension covering the calls it makes, rather than a types
  package, so the API surface the extension uses stays visible in review.
- **Checks.** `npm run lint` type-checks in strict mode and rejects
  patterns Manifest V3 or our security rules forbid: `eval`, `new
  Function`, `innerHTML` and scripts loaded from outside the extension.
  The build checks the manifest it writes: Manifest V3, every file it
  names present, and only permissions from an allow-list, so a new
  permission is a reviewed change. `npm test` runs Node's test runner on
  the parts that don't need Chrome. `scripts/check-extension.sh` runs
  both and is the `extension` job in the build workflow.

## Alternatives considered

- **Rust compiled to WebAssembly, or the Dioxus UI in the side panel.**
  One language with the app, but a service worker and content scripts
  still need JavaScript to load the module, Manifest V3 pages need the
  `wasm-unsafe-eval` policy, every panel opening loads the whole module,
  and the Dioxus CLI has no extension target. If the panel needs the
  app's chat view, it can show the host's own web UI instead (decided in
  #581).
- **A bundler such as Vite or esbuild, or a framework such as React or
  Svelte.** Useful once there are many modules or a large UI; neither is
  needed for a few small files, and each adds dependencies to keep up.
- **Plain JavaScript.** No compile step, but Chrome's API is easy to
  misuse by name or argument, which the type checker catches.

## Consequences

- `apps/extension/` has its own `package.json` and lock file, and CI
  installs `typescript` there.
- Every Chrome API the extension calls is declared by hand in
  `src/chrome.d.ts`; a new call means adding its declaration.
- The extension's strings come from the shared catalogue (ADR 0026,
  #654). The build writes each language's `extension.*` keys to
  `dist/i18n/`, and the manifest's own strings to `_locales/` in Chrome's
  format; the pages load the language chosen on the host at run time,
  since Chrome's own `chrome.i18n` only follows the browser's language.
