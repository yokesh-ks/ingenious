# 0017. Drive the browser over the DevTools Protocol with tokio-tungstenite

- **Status:** Proposed
- **Date:** 2026-12-08
- **PRD:** §6.1 Browser, §8 Architecture, §11 R4

## Context

PRD §6.1 Browser has the agent open a page in a headless Chromium-family
browser already installed on the user's machine and read it as headings,
text and numbered controls. The server is Rust (§8) and must work on a
fresh machine that has Node.js and git only (§6.2).

## Decision

Start the installed Chrome, Edge or Chromium with `--headless=new`
`--remote-debugging-port=0` and a fresh `--user-data-dir`, read the
DevTools port from its stderr, and talk to the page over a small
Chrome DevTools Protocol client written on `tokio-tungstenite` and
`futures-util`, both already workspace dependencies. The page is read with
`Accessibility.getFullAXTree` and printed in page order. The profile lives
in a per-session folder under the OS temp directory, outside the project.
The browser runs outside the command sandbox but only touches its profile.

## Alternatives considered

### A browser-automation crate (chromiumoxide, headless_chrome)

- Pros: typed CDP bindings, less code.
- Cons: a large generated dependency tree for the few calls needed.
- Rejected because: Principle VIII favours the smaller part.

### Bundle a browser or use Playwright from Node

- Pros: a known browser version.
- Cons: a large download, or a Node runtime dependency in the agent.
- Rejected because: an installed browser is enough and needs no download.

## Consequences

- With no browser found, the tool result says how to install one.
- Page load is polled with `readyState`. The CDP client hands events to whoever listens, such as the Browser tab's screencast (`Page.startScreencast` while a tab watches).
- Page text is returned marked as untrusted web content.
