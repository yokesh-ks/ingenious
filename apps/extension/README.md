# apps/extension — Chrome extension

The Chrome extension (PRD Part I §16): page context capture, a side panel
chat and browser actions for agents, each subject to approval. It pairs
with the local host through Settings → Pairing. Work is tracked by Epic
#415.

It is a Manifest V3 extension written in TypeScript with no framework and
no runtime dependencies, compiled by `tsc` alone
([ADR 0031](../../docs/decisions/0031-build-the-chrome-extension-with-typescript-and-no-framework.md)).
So far it has a toolbar button that opens a side panel, pairing with the
host, chat in the panel, and captures from the right-click menu; browser
actions come with the stories under the epic.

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

## Pair it with the host

1. In Ingenious, open Settings → Pairing.
2. Copy the pairing link, or just the code, into the side panel and
   choose **Pair**. A code alone goes to the host on this computer at
   `http://127.0.0.1:3000`; paste the whole link for another port or
   computer. For another computer, Chrome first asks to let the extension
   reach that address.
3. The panel says **Paired**, and Settings → Pairing lists the browser as
   "Chrome on" its system, with the kind **Browser extension**.

The device token stays in `chrome.storage.local`, which only the
extension reads; the host keeps only its hash. The panel checks the token
when it opens and every minute while it stays open, so revoking the
browser in Settings → Pairing disconnects it: the panel forgets the token
and says the browser was revoked. See
[docs/pairing.md](../../docs/pairing.md#the-chrome-extension).

After a rebuild, click the reload button on the extension's card.

## Chat in the side panel

A paired browser chats only after Chat is turned on for it in Settings →
Remote Control; until then the panel says so. Then the panel shows a
message box:

- Type a message and press Enter (Shift+Enter for a new line). The first
  message makes a new chat on the host, so it shows in the host's chat
  history like any other, and the reply streams into the panel.
- Tick **Attach this page** to send the current tab's title, address and
  text with the message (at most 20,000 characters of text). The page is
  read only when you send with the box ticked; nothing is read in the
  background. Chrome's own pages can't be read.
- **New chat** starts a fresh chat with the next message. Reopening the
  panel shows the chat it used last, if the host still has it.

The panel sends with `POST /api/sessions/{id}/agent-events/messages` and
follows the reply on the session's event stream, using the device token
(see [docs/protocol/agent-events.md](../../docs/protocol/agent-events.md)).
Reading the page uses Chrome's `activeTab` grant from clicking the
toolbar button; if Chrome hasn't granted it for the tab, the panel asks
you to click the Ingenious button on that page and send again.

## Capture a page, selection or screenshot

Right-click on a page for three menu items:

- **Send selection to Ingenious**, on selected text.
- **Send page to Ingenious**: the page's title, address and text.
- **Send screenshot to Ingenious**: the visible part of the tab, as a
  JPEG.

The click opens the side panel with the capture, where you choose where
it goes:

- **This chat**: sent as a message to the panel's chat, with the source
  address and, for a screenshot, the image. Needs Chat turned on.
- **A new artifact**: kept on the host as an artifact page that links to
  the source, in a new chat named after it.
- **The inbox**: kept the same way, and added to the Activity Inbox as a
  Capture item that opens that chat.

Nothing is captured without the click: Chrome grants the extension the
tab through `activeTab` for that click only. The capture waits in
`chrome.storage.session`, which Chrome clears when it closes, until you
send or discard it. Saving uses `POST /api/captures` on the host with the
device token, so it needs Chat turned on too.

## Let agents use this browser

Under the chat, **Let agents use this browser** is off until you turn it
on. Turning it on asks Chrome for access to your pages (the optional
`http://*/*` and `https://*/*` permissions); if you decline, it stays off.
While it's on and the panel is open, the panel offers the agent four
tools for the tab you're looking at:

| Tool | What it does | Asks you first |
| --- | --- | --- |
| `read_tab` | Reads the tab's title, address and text (at most 20,000 characters) | No |
| `navigate` | Opens an http or https address in the tab | Every time |
| `click` | Clicks an element found by CSS selector or visible text | Every time |
| `type` | Types into a field found by selector or label, and can press Enter | Every time |

Clicking, typing and opening an address are asked about every time, in
every approval mode, including full auto, and **Always allow** isn't kept
for them. The question shows in the panel with **Allow** and **Deny**, and
on the host, where either answer counts. The agent never types into a
password field.

The panel offers the tools over the host's browser bridge,
`/api/browser-bridge`, with the device token, so it needs Chat turned on
for this browser in Settings → Remote Control. The host records every
action in that device's Remote Control audit log, with the tool, the
address for `navigate`, and whether it worked. Closing the panel or
turning the switch off takes the tools away. See
[docs/toolsets.md](../../docs/toolsets.md#the-browser-bridge) for the
bridge itself.

## Language

The extension's words come from the shared catalogue in `locales/`
(ADR 0026): every key that starts with `extension.` is the extension's.
`npm run build` writes them to `dist/i18n/<code>.json` for each language,
and the manifest's name, description and toolbar title to
`dist/_locales/` in Chrome's format. Never edit those; change
`locales/en.json` and its translations.

The panel and the right-click menu show the language chosen on the host
(Settings, any paired surface), which the panel reads from
`GET /api/settings/interface` each time it checks the host. With no
choice made, they use the browser's language when at least 90% of the
extension's keys are translated into it, and English otherwise. A key a
language lacks shows in English.

Code shows words only through `t("extension.…")` from `src/lib/i18n.ts`,
and the page through `data-i18n` attributes. `npm run lint` fails on
words written in place (mark a literal that must stay, such as a version
number, with `// i18n: not translatable` above it, or `translate="no"` in
the page), and `npm test` and the UI's catalogue test fail on a key
`locales/en.json` doesn't have.

## Install a release

Each release has a zip of the extension, `ingenious-extension-<version>.zip`,
whose version matches the app. Get it from the release's assets on GitHub,
or from the `ingenious-extension` artefact of a run of the `extension`
workflow.

1. Unzip it into a folder you'll keep: Chrome loads the extension from
   that folder each time it starts.
2. Open `chrome://extensions`, turn on **Developer mode**, choose **Load
   unpacked** and pick the folder.
3. To update, unzip the new release over the same folder and click the
   reload button on the Ingenious card in `chrome://extensions`. Pairing
   is kept.

The extension isn't on the Chrome Web Store yet. Publishing there is a
person's step: upload the same zip in the Chrome Web Store developer
dashboard, which reviews it before it is listed.

## Package it

```sh
npm run package                 # writes release/ingenious-extension-<version>.zip
npm run package -- --tag v2.0.0 # also fails unless the version is 2.0.0
```

`npm run package` builds `dist/`, sets the manifest's version to the
workspace version in `server/Cargo.toml` (a pre-release such as
`2.0.0-beta.1` becomes version `2.0.0` with that `version_name`), checks
the manifest again and zips `dist/`. The same files give the same zip.
The `extension` workflow runs it from the Actions tab, and `desktop.yml`
calls that workflow on a version tag, so the zip joins the installers on
the draft release.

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
| `src/background.ts` | The service worker: the toolbar button and the right-click captures |
| `src/sidepanel/` | The side panel page, its script and its style |
| `src/lib/` | Logic shared by the pages, tested without Chrome: pairing, storage, the panel's state, chat, the event stream, page context, captures and browser actions |
| `src/chrome.d.ts` | The Chrome API calls the extension makes |
| `tools/manifest-check.ts` | The build's manifest check and permission allow-list |
| `tools/locales.ts` | Turns the shared catalogue into the extension's strings at build time |
| `tools/release.ts` | The release version and the zip writer used by `npm run package` |
| `scripts/` | The build, lint and package scripts |
| `test/` | Tests run by `npm test` |
