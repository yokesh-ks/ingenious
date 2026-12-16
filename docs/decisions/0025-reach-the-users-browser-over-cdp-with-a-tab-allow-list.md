# 0025. Reach the user's browser over the DevTools Protocol with a tab allow-list

- **Status:** Proposed
- **Date:** 2026-12-16
- **PRD:** §6.1 Browser, §7 Security, §11 R4

## Context

PRD §6.1 Browser adds Use my browser: for one session, the agent works in
a new tab of the user's running Chrome or Edge, with the user's sign-ins.
It is off by default, each tab needs the user's approval and shows a
banner, and the agent cannot list, read or act on a tab it did not open.
The agent's own browser already speaks the Chrome DevTools Protocol over
`tokio-tungstenite` (ADR 0017), and its tools must stay the same.

Two ways to reach the user's browser were on the table: a small Ingenious
browser extension talking to the server over `localhost`, or the
DevTools Protocol to the user's browser.

## Decision

Connect to the user's browser over the DevTools Protocol, reusing the
ADR 0017 client.

- **Finding it.** A Chrome or Edge that allows remote debugging (turned on
  by the user at `chrome://inspect/#remote-debugging`, or started with a
  debugging port) writes a `DevToolsActivePort` file to its user-data
  folder. Ingenious reads that file in the usual Chrome, Edge and Chromium
  folders and connects to the browser-wide address on `127.0.0.1` only.
  The browser may ask the user to allow the connection.
- **Opening a tab.** On the session's first `browser_open`, Ingenious asks
  "Agent wants to open a tab at <address> in your browser" through the
  existing approval flow, as a new `browser_tab` approval kind asked in
  every approval mode and never remembered ("Always allow" approves one
  tab). Nothing reaches the browser before the user approves. Then it
  creates a blank tab (`Target.createTarget`), attaches to it with a
  flattened session, and drives it with the same page driver as the
  agent's own browser: `Browser` keeps its tools and holds a
  `BrowserBackend`, either its headless process or a lease on the user's
  tab.
- **The allow-list.** Each connection keeps the tabs it opened. It only
  attaches to or closes a tab on that list, and refuses any other without
  asking the browser. A tab's connection is bound to that tab's session
  and passes a gate before every request: the tab must still be on the
  list, and the method must be one of the page driver's own (reading,
  clicking, typing, scrolling, screenshots, the live view). Methods that
  reach past the tab, such as `Target.getTargets` or
  `Network.getAllCookies`, are refused. The browser-wide connection is
  private to the allow-list code, so no other code can send to it.
- **The banner.** A script added with
  `Page.addScriptToEvaluateOnNewDocument` shows "Ingenious: the agent is
  controlling this tab" across the top of every page the tab loads,
  hidden from the accessibility tree so the agent does not read it, and
  letting clicks through.
- **Handing back.** `browser_close`, turning the setting off and closing
  the session drop the lease, which removes the banner and its script and
  detaches. The tab stays open for the user.
- **The setting.** Use my browser lives beside network access in the
  session's sandbox settings (`SandboxInfo.use_my_browser`, `PATCH
  /api/sessions/{id}/sandbox`), with a warning about sign-ins. Like the
  session's network switch, it is held in memory, so a server restart
  turns it off again. A tab of the user's browser reaches the web as the
  user's browser does; the session's network rule stays a rule for
  commands and the agent's own browser.

### Security review

- **What remote debugging exposes.** While the user allows remote
  debugging, any program on the machine that can connect could control
  the whole browser. This exposure comes from the user's own browser
  setting, not from Ingenious, and the browser's own consent prompt and
  infobar mark it. Ingenious connects only to loopback addresses and does
  not turn the setting on for the user.
- **What Ingenious can do with it.** Only the allow-list code holds the
  browser-wide connection, and it can only open a blank tab, attach to a
  tab it opened, close such a tab and detach. Every request to a tab goes
  through the gate. The tests send requests about another tab and
  browser-wide methods and check that none reaches the browser.
- **Consent.** Off by default, per session; each new tab is approved by
  the user even in Full-auto, with its address shown; navigating inside
  an approved tab does not open a new one, so it does not ask again. A
  form submission inside the tab still follows the approval mode.
- **Prompt injection.** Page text stays marked as untrusted web content.
  With the user's sign-ins, a hostile page could try to steer the agent;
  the per-tab approval, the banner and the approval mode for form
  submissions limit what it can do unseen.
- **Not covered.** A page's own scripts can remove the banner in that
  page; the browser's infobar remains. Headless mode (`ingenious exec`)
  cannot answer the tab approval, so it stops and says why.

## Alternatives considered

### A small Ingenious browser extension over `localhost`

- Pros: works without remote debugging; the extension API can scope the
  agent to tabs it created.
- Cons: a second codebase in another language, packaged and installed per
  browser (a store listing, or developer-mode loading), plus its own
  authenticated `localhost` channel to the server, kept in step with the
  page driver.
- Rejected because: Principle VIII. The DevTools Protocol is already in
  the agent, and the allow-list and method gate give the same scoping in
  far less code.

### Start a separate browser with a debugging port

- Pros: no browser setting for the user to change.
- Cons: recent Chrome versions refuse a debugging port on the default
  profile, so a separate profile is needed, and it has none of the user's
  sign-ins, which is the point of the feature.
- Rejected because: it does not meet the outcome.

## Consequences

- The user turns on remote debugging in their browser once; until they
  do, `browser_open` says how.
- One connection per tab; the browser may ask the user to allow each.
- A new page method the driver needs must be added to the tab gate's list
  before it works in the user's tab.
- No new crate, service or runtime.
