# apps/extension — Chrome extension

The Chrome extension (PRD Part I §16): page context capture, a side panel
chat and browser actions for agents, each subject to approval. It pairs
with the local host through Settings → Pairing. Work is tracked by Epic
#415.

It is a Manifest V3 extension written in TypeScript with no framework and
no runtime dependencies, compiled by `tsc` alone
([ADR 0031](../../docs/decisions/0031-build-the-chrome-extension-with-typescript-and-no-framework.md)).
So far it has a toolbar button that opens a side panel; pairing, chat,
capture and browser actions come with the stories under the epic.

## Build and load it

Node.js 22 or later.

```sh
cd apps/extension
npm ci
npm run build
```

`npm run build` writes `dist/`. To load it:

1. Open `chrome://extensions` in Chrome 116 or later (or another
   Chromium-based browser).
2. Turn on **Developer mode**.
3. Choose **Load unpacked** and pick `apps/extension/dist`.
4. Pin Ingenious from the extensions menu, then click its toolbar button.
   The side panel opens and says that this browser isn't paired yet.

After a rebuild, click the reload button on the extension's card.

## Checks

```sh
npm run lint   # strict type check, then the Manifest V3 and security rules
npm test       # builds, then runs Node's test runner
```

`scripts/check-extension.sh` runs both, and is the `extension` job in the
build workflow. The build also checks the manifest it writes: every file
it names must be present, its pages may load only the extension's own
files, and it may ask only for the permissions on the allow-list in
`tools/manifest-check.ts`, so adding a permission is a reviewed change.

## Layout

| Path | What it holds |
| --- | --- |
| `src/manifest.json` | The manifest, copied into `dist/` |
| `src/background.ts` | The service worker |
| `src/sidepanel/` | The side panel page, its script and its style |
| `src/lib/` | Logic shared by the pages, tested without Chrome |
| `src/chrome.d.ts` | The Chrome API calls the extension makes |
| `tools/manifest-check.ts` | The build's manifest check and permission allow-list |
| `scripts/` | The build and lint scripts |
| `test/` | Tests run by `npm test` |
