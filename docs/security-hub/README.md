# Security Hub

The Security page (PRD 2.0 §13) keeps what scans and connected tools find
about your repositories. It has eight sections, each at its own address:

| Section | Address | What it holds |
| --- | --- | --- |
| Overview | `/security` or `/security/overview` | Open findings and threats by severity, and the scans |
| Findings | `/security/findings` | Vulnerabilities, leaked secrets and risky code |
| Threats | `/security/threats` | Weaknesses an attacker could use, red-team results included |
| Red Teaming | `/security/red-teaming` | Approved adversarial simulations, run in a sandbox |
| Security Bot | `/security/security-bot` | A chat for triage, questions and fixes you approve |
| Connections | `/security/connections` | External security tools |
| Scans | `/security/scans` | Dependency, secret and code scans |
| Sessions | `/security/sessions` | Scan and fix sessions, with their pull requests |

An address the page does not know opens the Overview. Until a section has
something to show, it says what will appear there.

## Overview

`GET /api/security/overview` answers the counts the Overview shows:

- `findings` and `threats`: open ones by severity (`critical`, `high`,
  `medium`, `low`, `info`). Dismissed findings and false positives are
  not counted.
- `scans`, `running` (queued or running) and `last_scan_at`.

## Findings model

Every scanner writes findings in one model (`security_findings`): the
repository, the scanner, a fingerprint that makes it the same finding on
the next scan, its kind (`finding` or `threat`), severity, title and
detail, and where they apply the package, version, advisory, fix, path and
line. A finding reported again is updated and keeps its status, so one you
dismissed stays dismissed.

## Scans (#546)

`POST /api/security/scans` with `{ project_id, branch?, kind }` starts a
scan of a repository and answers it queued (202). It also makes a session
in that repository, titled `Security scan: <type>`, which the Scans list
links to. `GET /api/security/scans` lists the latest scans and
`GET /api/security/findings` the findings, worst first.

A scan copies the files each scanner reads into a folder of its own, from
the branch when one is named (`git show <branch>:<file>`) or from the
working copy, so the repository is never changed. Only files at the
repository's root are read for now.

| Scan type | Scanner | Reads | Runs |
| --- | --- | --- | --- |
| `dependencies` | `npm-audit` | `package-lock.json` | `npm audit --json --package-lock-only` |
| `dependencies` | `cargo-audit` | `Cargo.lock` | `cargo audit --json --file Cargo.lock` |
| `dependencies` | `pip-audit` | `requirements.txt` | `pip-audit -r requirements.txt -f json` |

The tools are not bundled: a scanner whose tool is not installed is
skipped and named in the scan's note. A scan ends `done` when at least
one scanner ran, and `failed` when none did.

Each report is read into the same finding: severity, title, package,
installed version, advisory id and fix. `pip-audit` reports no severity
and RustSec advisories often have none, so those count as medium unless a
CVSS 3 vector rates them. A finding's fingerprint is
`package@version:advisory`, so scanning again updates it and keeps its
status.

## Secret and code scans (#547)

The `secrets` and `code` scan types are built in, so they need no tool
installed. They read every file of the repository: at the branch when one
is named (`git ls-tree` and `git cat-file`), otherwise the working copy's
tracked and unignored files. Vendored and built folders (`node_modules/`,
`vendor/`, `target/`, `dist/`, `build/`), lock files, minified bundles,
binary files and files over 1 MB are skipped, and a scan reads at most
20,000 files.

The secret scanner flags well-known keys (AWS, GitHub, GitLab, Slack,
Google, Stripe, OpenAI, Anthropic, private key blocks) and secrets
assigned in plain text (`password = "..."`), leaving out obvious
placeholders. A finding never holds the secret: its detail shows the line
with the value cut to its first four characters and stars, and its
fingerprint is a digest of the value, so moving the line keeps the same
finding.

The code scanner flags risky patterns by file type: `eval` and `exec`,
HTML written from a value, shell commands built from values, SQL built
from strings, certificate checks turned off, MD5 or SHA-1, and Python
objects loaded from untrusted data. Commented-out lines are skipped. Each
finding names its rule in `advisory` and how to fix it in `fix`.

## Triage (#548)

`GET /api/security/findings` takes `kind` (`finding`, the default, or
`threat`), `severity` (a comma-separated list) and `status` (`open`, the
default, `dismissed`, `false_positive`, `fixed` or `all`). The Findings
and Threats sections filter with severity buttons and a status menu, and
each item opens a detail.

- `PUT /api/security/findings/{id}/status` with `{ status, reason }`
  dismisses a finding or marks it a false positive, which needs a reason,
  or reopens it. A finding keeps its status when a later scan reports it
  again.
- `POST /api/security/findings/{id}/work-item` links the work item named
  in `{ work_item_id }`, or creates one when none is named: titled
  `Fix: <finding>`, labelled `security`, with a priority from the
  severity (critical is urgent) and the finding's details as its
  description. New items go through the Work page's rules for new items.

Sending a finding to the Security Bot comes with #552.

## Fix with Ingenious and Sessions (#549)

An open finding's detail has **Fix with Ingenious**.
`POST /api/security/findings/{id}/fix` starts a session in a new git
worktree of the finding's repository, titled `Fix: <finding>`, and sends
the agent the finding (package, advisory, suggested fix, file and
details) with a request to fix it and open a pull request. The
repository has to be open in Ingenious; otherwise the request is refused.
The page then opens the session.

`GET /api/security/sessions` lists the sessions scans ran in and the fix
sessions, newest first; the Sessions section splits them into active and
past and re-reads the list every 10 seconds. A fix session that opened a
pull request shows its state, read from GitHub until it is merged or
closed (the last state read is kept for when GitHub cannot be reached).
When it is merged, an open finding becomes `fixed`, with the pull
request's address as the reason.

## Connections (#550)

A connection syncs findings from an external security tool into the
Hub. It names a provider, the repository it checks, and optionally a
name and another address for the provider's API (a mirror). A provider
that signs requests needs an API key, which goes to the secret store and
is sent as a bearer token; the list shows only its last characters.

- `GET /api/security/providers` lists the providers. The first is
  [OSV](https://osv.dev), the open vulnerability database, which needs
  no key.
- `GET`/`POST /api/security/connections` lists and adds connections;
  `DELETE /api/security/connections/{id}` removes one and its key (the
  findings it synced stay).
- `POST /api/security/connections/{id}/sync` answers 202 and syncs in
  the background; a second sync while one runs answers 409.

An OSV sync reads the pinned packages from the repository's
`Cargo.lock`, `package-lock.json` and `requirements.txt` files (outside
`node_modules` and `vendor`), asks OSV's batch query about them, reads
each vulnerability's record, and keeps one finding per package and
vulnerability with scanner `osv-<ecosystem>`, the record's severity
(its database's word, else its CVSS vector, else medium), the first
fixed version and the lock file it came from. A connection shows its
status (`new`, `syncing`, `ok`, `error` with the reason), its last sync,
the findings the last good sync reported, and the provider's rate limit
when it sends the usual rate limit headers. OAuth providers come later.

## Red teaming (#551)

Red Teaming asks for an adversarial simulation against one repository. You
pick the repository and one or more scenarios (prompt injection, injection,
auth bypass, secret exposure, SSRF, supply chain). A request is only saved;
nothing runs until you press **Approve**, and **Reject** ends it unrun.

An approved simulation opens a session in its own worktree. Its commands are
confined to that worktree with no network. If the machine has no active
sandbox, the simulation ends as failed and the agent is never sent anything.
The agent is told to change, push and fetch nothing and to report each
weakness as a `THREAT:` line of JSON. When the turn ends, those lines are kept
as threats in the Threats section, de-duplicated per scenario, title and path.

Host routes: `GET /api/security/scenarios`, `GET`/`POST
/api/security/simulations`, `POST /api/security/simulations/{id}/approve` and
`/reject` (409 once decided).

## The Security Bot (#552)

Each repository gets a Security Bot: a bot in the roster, named after the
repository, that works in its folder. Open a finding and choose **Ask the
Security Bot**. Its chat opens with the question already asked: how serious
the finding is here, whether it looks like a false positive, and how to fix
it.

- **It sees the findings.** The chat is told about the repository's open
  findings, worst first (up to 30). When the chat is not working, asking
  again opens it with the findings as they are now.
- **Fixes need approval.** The bot always uses the Ask approval mode, so
  every file it changes and every command it runs waits for your approval.
  Editing the bot to another mode is refused.
- **Conversations are kept.** The chat is the bot's own chat, so it stays in
  the Chats list and opens again from the Bots page.

The bot suggests dismissing a finding but never does it; you decide in the
Findings list. `POST /api/security/bot` takes `{ "repo": "/path" }` or
`{ "finding_id": "…" }` and answers the bot.

## Plan gating (#553)

The Security Bot comes with the Pro, Team and Enterprise plans. The plan is a
setting, chosen in the Security Bot section (`PUT /api/security/plan` with
`{ "plan": "free" | "starter" | "pro" | "team" | "enterprise" }`); nothing
saved means Free. `GET /api/security/bot` answers the plan, whether it
unlocks the bot, and each repository's bot.

On Free and Starter an upgrade banner shows in the Security Bot section, in
a finding's detail and in the bot's chat. The Open and Ask buttons and the
chat's input are disabled, and the host refuses `POST /api/security/bot`
with 403. Past chats can still be read.
