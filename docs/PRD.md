# Ingenious — Product Requirements Document

| | |
|---|---|
| **Status** | Draft v2.0 |
| **Owner** | yokesh-ks |
| **Last updated** | 2026-12-16 |

---

This document has two parts. **Part I** is Ingenious 2.0, the product the
project is now building. **Appendix A** keeps the first-release
requirements (Draft v0.5) that the shipped agent and web UI trace to.
References written before 2026-12-16 as "PRD §6.x" or "PRD §7" to "§12"
point at Appendix A. Where Part I and Appendix A disagree, Part I wins.

Product sources and inspiration for Part I are listed in
[ingenious-2.0-references.md](reference/ingenious-2.0-references.md).

**Product:** Ingenious (open source)
**Target user:** individual developers and solo builders
**Operating model:** a personal software factory: one developer supervising AI experts across the full software lifecycle
**Distribution:** package-based open source (modular, versioned, registry-driven)
**Surfaces:** Desktop App, Web App, Android App, Chrome Extension, Marketing Website, Package Registry and CLI
**SideRail features (9):** Chat, Work, Bots, Scheduled, Artifacts, Reviewer, Security, Usage, Settings
**Cross-cutting packages:** `ai-elements`, `DotMatrix`, `@ingenious/agent-ui-*`

# Part I — Ingenious 2.0

## 1. Executive summary and product vision

Ingenious is an open-source, AI-native engineering workbench built so that
**one developer can work like a full engineering team**.

It is not an enterprise platform. There is no organization administration,
no multi-tenant intake and no team governance overhead. It is a personal
command center where a solo developer can chat, plan, code, automate,
review, secure and track AI spend.

### 1.1 Strategic bets

1. **Context first, not snippet first.** Agents must understand the whole
   codebase, its dependencies and the developer's personal context to be
   trusted on real work. Ingenious invests in local codebase indexing,
   persistent memory, project rules, session search and cross-session
   recall.
2. **End-to-end lifecycle automation.** Agents work across the lifecycle:
   ticket, investigated change, tested PR, substantive review,
   vulnerability patch, incident diagnosis. Every stage has a home: Work
   Items, Work Sessions, IDE, Reviewer, Security, Scheduled and Usage.
3. **The human supervises at checkpoints.** The developer moves from doing
   every step to supervising agents. Auditability, approval cards, policy
   rules, checkpoints, time travel and a unified Activity Inbox let the
   developer review decisions rather than watch every action.
4. **A software factory operating model.** AI experts handle repeatable
   workflows while the developer decides. This is expressed through Solo
   Playbooks, Bots, Routines, Scheduled automations and a background host
   daemon that keeps work moving when the window is closed.
5. **Measurable throughput and resilience.** Faster time to merge, higher
   personal throughput, automated CVE remediation and incidents diagnosed
   before the developer sits down. Usage, analytics, Reviewer metrics and
   Security posture make these visible.

### 1.2 Package philosophy

Ingenious is distributed as a **modular package ecosystem**:

- **Modular codebase:** every capability is a discrete, reusable unit.
- **Manifest and metadata:** every package declares identity, version,
  permissions, dependencies, capabilities and entrypoints.
- **Semantic Versioning:** strict SemVer for safe composition and upgrades.
- **Registry and manager:** a registry and the `ingenious` CLI for
  discovery, install, update, verification and publishing.
- **Open source by default:** all packages are public, inspectable and
  reusable.

## 2. Product surfaces

| Surface | Purpose |
| :--- | :--- |
| **Desktop App** | Native personal workbench built from the shared React UI; runs or connects to a local host, and a background host daemon keeps agents, schedules and jobs running when the window is closed |
| **Web App** | The same React UI served to the browser, connected to a paired host (`npx ingenious` starts the host and opens it) |
| **Android App** | Paired companion and remote-control client (remote chat and remote control) |
| **Chrome Extension** | Browser interaction, page context, browsing agent and WebFetch |
| **Marketing Website** | Public site built in Astro with a clean, minimal theme and shadcn-style components |
| **Package Registry and CLI** | Discover, install, version, verify and publish packages |

## 3. Target user and operating model

- **Primary user:** a solo developer, indie hacker or small-project maintainer.
- **Daily loop:** morning triage, investigate a work item, run an agent
  session, supervise approvals, review PRs, remediate security findings,
  check usage spend, publish artifacts or notes.
- **Supervision model:** the developer sets rules, approvals and budgets;
  agents execute; the developer decides at checkpoints.
- **No team overhead:** no intake, no multi-tenant organization settings,
  no role-based access control, no SSO or SCIM, no enterprise compliance
  exports.

## 4. Package-based open source model

### 4.1 Core components

- **Modular codebase:** every feature is one or more packages,
  independently buildable, testable and versioned.
- **Manifest and metadata:** each package declares name, id, version
  (SemVer), description, author, license, capabilities, permissions,
  dependencies, entrypoints, compatibility and integrity.
- **Semantic Versioning:** `MAJOR.MINOR.PATCH`; published versions are
  immutable; dependency ranges are enforced.
- **Registry and manager (`ingenious` CLI):** search, install, remove,
  update, list, info, publish, verify, lint, init and lock. Installation is
  local first, with integrity and signature verification.

### 4.2 Package types

- **UI packages:** workbench components, `ai-elements` patterns, Artifact
  templates, `DotMatrix`.
- **Agent UI packages:** the `@ingenious/agent-ui-*` family (§20).
- **Tool packages:** shell, Git, files, browser, search, messaging,
  scheduler, memory, RPC tools, WebFetch.
- **Connector packages:** messaging platforms, app connectors, MCP
  connectors.
- **Provider packages:** model providers and usage providers.
- **Skill packages:** procedural memory skills in the open Agent Skills
  format.
- **Scanner packages:** security scanners with unified findings.
- **Bot engine packages:** bring-your-own third-party CLI agent engines.
- **Backend packages:** execution backends (local, Docker, SSH, remote
  sandbox).
- **Template and playbook packages:** Artifact templates, project
  templates, Solo Playbooks.
- **Remote control packages:** remote view and control modules with
  explicit permissions.
- **Harness-compatible packages:** popular agent-harness plugins
  reimplemented natively.

## 5. Architecture and engineering principles

Ingenious uses a two-layer architecture without exposing implementation
detail to end users:

- **Shared React UI:** one UI codebase builds as both the desktop app
  and the web app. It owns presentation only: view state, layout,
  rendering and input. It renders Git review, previews, terminals,
  automation setup and notifications, and reaches platform features
  through one platform layer.
- **Local core engine (host):** the Rust host. It owns agent execution,
  the tool registry, permissions, policy rules, persistence, scheduling,
  bots, review, security, usage polling, pairing and remote control.
- **Background host daemon:** keeps Scheduled tasks, Bots, Reviewer jobs,
  Security scans and Routines running when the desktop window is closed.
- **Thread-first work model:** work is organized around durable threads and
  sessions mapped to Git worktrees, not ephemeral prompts.
- **Policy as a product surface:** sandboxing, approval rules, writable
  roots, network policy, project rules (`AGENTS.md`), skills, hooks and
  plugins are first-class primitives.
- **Unified protocol:** Desktop, Web, Android and the Chrome Extension use
  the same capability-negotiated host connection. There is no separate
  Android backend and no cloud dependency.
- **Observability:** structured logs, optional error reporting and a
  developer inspector. No telemetry by default.

### 5.1 Shared React UI

Desktop and Web are built from one shared React UI codebase in
`apps/web/`, with no per-platform view forks (ADR 0035).

| Layer | Choice |
| :--- | :--- |
| **UI framework** | React with TypeScript in strict mode, built with Vite as a single-page app |
| **Component system** | shadcn/ui, copy-in components owned by the project |
| **Routing and data** | TanStack Router (client-side, type-safe routes), TanStack Query for host reads, writes and the live-event cache |
| **Tables, forms and lists** | One shadcn data table on TanStack Table, TanStack Form, TanStack Virtual |
| **Styling** | Tailwind CSS v4 and Ingenious design tokens |
| **Icons** | Lucide icons |
| **Web target** | The built bundle, served by the host |
| **Desktop target** | The same bundle in a native desktop shell chosen in an ADR |

- **Host and UI boundary:** the UI owns presentation; the host owns
  execution: the agent loop, scheduling, tools, files, terminals, bots,
  artifacts, review, security, usage, pairing and persistence.
- **One protocol, several transports:** the desktop app connects to a
  local or embedded host; the web app connects to a paired host over
  WebSocket or server-sent events. The UI depends only on the versioned
  host protocol and does not know whether the host is local or remote.
- **Platform capabilities:** folder picker, notifications, tray and menu
  bar, window controls, deep links, clipboard, terminal launch and
  autostart go through one platform layer with desktop and web
  answers, so views never call a browser or desktop API directly.
- **Performance invariants:** no UI-thread blocking; rendering performs no
  I/O; long lists are virtualized; streaming and terminal output are
  batched.
- **Owned components:** shadcn/ui components live in the app,
  pinned so upstream breaking changes are absorbed deliberately.
- **Tooling:** Vite builds the app; Vitest runs its tests, Oxlint lints,
  Biome formats and `tsc` type-checks it in CI. Protocol types are
  generated from the host's `api-types` crate, and CI fails if they
  drift.

**Stacks:**

| Surface | Stack |
| :--- | :--- |
| Desktop app and web app | React, TypeScript, shadcn/ui and TanStack, on the host protocol |
| Host, CLI and packages | Rust; local data is SQLite |
| Android app | Kotlin and Jetpack Compose |
| Chrome Extension | A browser-extension stack chosen in an ADR |
| Marketing website | Astro |

### 5.2 Human-language localization

The Multi-Language addendum (v0.2) asks that people use Ingenious in their
own language. It covers human-language text in the desktop app, the web
app, the Android app and the Chrome Extension. Support for programming
languages is a separate matter.

**Goals:** people use the app in their preferred language; onboarding and
task completion improve for developers whose first language is not
English; Indian regional languages and the main global developer
languages are supported without translating code; and adding a language
needs no code change.

**Non-goals for the MVP:** translating programming languages, code
keywords, API names, CLI flags, stack traces or package names; localizing
editor behaviour or compiler output; right-to-left layout (Arabic is
phase 2); and voice interfaces or localized AI chat responses.

| Phase | Languages (BCP 47 codes) |
| :--- | :--- |
| **Source** | English (`en`) |
| **M1 (MVP)** | Hindi (`hi`), Tamil (`ta`), Telugu (`te`), Kannada (`kn`), Spanish (`es`), Simplified Chinese (`zh-Hans`), French (`fr`), German (`de`), Japanese (`ja`) |
| **M2** | Arabic (`ar`, right to left), Brazilian Portuguese (`pt-BR`), Korean (`ko`), Malayalam (`ml`), Marathi (`mr`), Bengali (`bn`), Gujarati (`gu`) |
| **M3** | Further languages on demand, such as Traditional Chinese, Russian, Indonesian, Turkish, Vietnamese, Italian, Polish and Thai |

**Milestones:** M0 builds the localization system, extracts every string
and sets the English baseline; M1 ships the MVP languages; M2 adds Arabic
with right-to-left layout and the other phase 2 languages; M3 adds
languages as people ask for them.

**Requirements:**

| ID | Requirement |
| :--- | :--- |
| FR1 | A language selector in Settings and in onboarding |
| FR2 | The language preference persists across sessions and surfaces |
| FR3 | UI strings, onboarding, notifications, plan text, help content and common errors are localized |
| FR4 | Code, API names, CLI flags, stack traces and technical identifiers stay in English |
| FR5 | A shared technical glossary keeps terms consistent across languages |
| FR6 | A missing translation falls back to English, key by key |
| FR7 | Dates, numbers and currency follow the locale |
| FR8 | Translations carry string IDs, versions and review status |
| FR9 | Tamil, Telugu and Kannada scripts render correctly |
| FR10 | A pseudo-localization mode finds untranslated and clipped text before release |

- **No hard-coded UI strings:** every string a person reads comes from
  the catalogue by key, and CI fails on a missing key.
- **Switching:** changing language does not reload the app where that
  can be avoided.
- **Quality:** native speakers review every MVP language before general
  availability; localized screens meet WCAG 2.1 AA basics.
- **Content rules:** translate instructional text and keep technical
  terms such as `API`, `async` and `JWT` in English where that reads
  naturally; never translate keywords, function names or error codes;
  show each language's name in its own script, such as தமிழ், తెలుగు,
  ಕನ್ನಡ, हिन्दी, 日本語, Deutsch and Français.
- **Consistency:** the desktop and web UI, the Android app and the
  extension share one catalogue and one glossary.
- **Success measures:** at least 90% translation coverage for each MVP
  language; at least 25% of people in target markets choose a language
  other than English; better onboarding and task completion than the
  English-only baseline; fewer language-related support requests; and no
  rise in crash or error rates.
- **Risks:** poor translation of technical terms (the glossary and native
  developer review), broken Indic rendering (script QA and
  pseudo-localization), awkward mixing of English terms (native review),
  upkeep of translations (string IDs and review status) and missing
  strings in production (English fallback and a CI key check).

ADR 0026 records the catalogue format, locale codes and fallback rules.

## 6. Core navigation and global productivity surfaces

### 6.1 SideRail features (exactly 9)

| # | Feature | Purpose |
| :--- | :--- | :--- |
| 1 | **Chat** | Privacy-focused answering engine and conversations with projects and recent chats |
| 2 | **Work** | Personal workspace, repositories, IDE and agent work sessions |
| 3 | **Bots** | Local-first AI teammates with skills, plugins, connectors, tools and messaging |
| 4 | **Scheduled** | Host-owned automation tasks with receipts |
| 5 | **Artifacts** | Live, interactive, self-contained web pages |
| 6 | **Reviewer** | Automated AI pull request reviews |
| 7 | **Security** | Security Hub with scanning, red teaming and the Security Bot |
| 8 | **Usage** | AI coding subscriptions, API spend and budget guardrails |
| 9 | **Settings** | Global configuration including Pairing, Remote Control, Rules & Memory and Backup |

### 6.2 Global top-bar elements

- **Activity Inbox (bell icon):** one triage list for approval requests,
  finished and failed runs, completed reviews and scans, routine
  deliveries, usage and budget alerts, and agent questionnaires.
  Filterable and actionable, and mirrored as Android notifications.
- **Focus Mode:** hides the SideRail and secondary panels to leave only the
  active session or work item, with optional Pomodoro and time blocking.
- **Command Palette:** global search and command execution.
- **Artifacts access:** the Artifacts screen opens from the command palette
  (`Open Artifacts`), a shortcut, session links and feature integrations.

## 7. Feature: Chat

A privacy-focused AI answering engine and conversation surface.

- **Conversation surface:** New Chat, New Project, Projects and Recent
  Chats. Threaded messages with streaming, stop, regenerate,
  edit-and-branch, copy, and Markdown, code and maths rendering.
  Attachments (PDFs, text, images, repository context). Per-chat model
  override and thinking effort. Projects with shared instructions, a
  default model and files.
- **Answering engine:** Speed, Balanced and Quality search modes with token
  budgets. Source selection (web, discussions, academic papers).
  Domain-specific search. Image and video search. Private web search
  through SearXNG with engine management. Cited answers. Contextual widgets
  (weather, calculations, stocks, quick lookups). A Discover feed. Local
  search history. Smart suggestions. Document Q&A.
- **Waypoints:** persistent personal spaces with custom system instructions
  and context. Waypoint crons use Scheduled semantics.
- **Scratchpad:** AI-assisted notes and canvas with versioning, templates,
  research chat and AI Presentations (beta) exporting PPTX. One-click
  promotion to the Work Wiki or an Artifact.
- **Providers and performance:** Ollama local models; OpenAI, Anthropic,
  Google Gemini, Groq and other providers. A model picker with a provider
  rail. Model statistics (tokens and latency). A model task queue that
  avoids reloading models into VRAM. An OpenAI-compatible local API.
- **MCP and API:** a standalone MCP server (stdio, HTTP, SSE). Scoped API
  keys with rate limiting and an in-app playground. A REST API.
- **Privacy and security:** private search, local-first history, a
  credential vault in the OS keychain, SSRF protection, secret masking and
  CSRF validation.

## 8. Feature: Work

A personal workspace with full work tracking and agent work sessions.
Intake is out of scope.

### 8.1 Work tracking (personal)

- **Work Items:** all views, filters, grouping, custom properties, types,
  hierarchy, epics and relations.
- **Cycles and Milestones, Modules, Views, Wiki, Pages, Dashboards,
  Analytics, Initiatives, Workflows, Automations, Templates, Worklogs,
  Releases and Customers.**
- **Work sidebar:** New Session, then Workspace (collapsible: Repositories,
  Views, Milestones, Analytics, Archives, Dashboards, Trash, Wiki), then
  the Repositories session list.
- **Code module:** Projects are called **Repositories** everywhere. An
  embedded IDE workbench with a file tree, a first-class file viewer, a
  terminal, search, commands and settings.
- **Kanban:** Work Item views with a Board/List switch, search, display
  options and filters (Status, Repository, PR, Agent, Clear), and session
  cards (Running, Waiting for Review, Done) with PR, CI and agent status,
  timestamps and sub-sessions.
- **Timesheet:** per-work-item logging, timer start and stop, daily and
  weekly views, an approval flow, worklog tables, CSV and Excel export and
  a documented worklog API.
- **Monorepo and multi-repository workspace:** group several repositories
  into one workspace with cross-repository search and agent context.

### 8.2 Work sessions

Work sessions have the full feature set of a modern open agent harness:

- **Session model:** durable session identity; history persistence and
  replay; create, resume, archive and delete; cold and active behaviour;
  context from files, diffs, terminal, tools, WebFetch, connectors and
  memory; streaming with stop, regenerate and edit-and-branch; attachments
  and project instructions (`AGENTS.md`); per-session model, provider and
  thinking effort; the model task queue; subagents, sub-sessions and
  handoff; approval cards and policy rules; session search and
  cross-session recall; export, share and artifact publication.
- **Harness features:** agent loop, tools and toolsets, skills, plugins,
  connectors, messaging, the memory and learning loop, subagents,
  execution backends, scheduled automations, session search and recall,
  context files, approvals and policy.
- **Built-in plugins:** popular agent-harness plugins are reimplemented as
  first-class Ingenious packages with manifests, permissions, SemVer and
  registry entries.
- **Compatibility:** timing and scheduling semantics follow Scheduled;
  common harness slash commands map to Ingenious commands; session search
  and memory nudges; procedural skills in the Agent Skills format.
- **Session UI:** session list and detail, streaming transcript, tool calls,
  approvals, subagents, terminal and tool output, sources and citations,
  artifact links, a run panel, DotMatrix status indicators, and controls
  for stop, retry, branch, compact and insights.
- **Plan Mode and Build Mode:** a global toggle, with a per-session
  override, that keeps agents in read-only planning before they may write
  files or run shell commands.

### 8.3 Checkpoints and time travel

- Snapshot the working tree and relevant files before every agent session,
  or on demand.
- Compare, diff and restore any checkpoint from the session timeline with
  one click.
- Checkpoints are session-scoped, pruned by a retention policy and do not
  touch the user's Git commits.
- Restore needs confirmation and is audited.

### 8.4 Codebase intelligence and personal ops

- **Context-first indexing:** a local index of files, symbols and
  dependencies.
- **Impact pre-check:** before a risky edit the agent shows what depends on
  it and offers a plan.
- **Personal ops viewers (packages):** optional read-only viewers for
  SQLite and Postgres, `.env` files and container status inside the Work
  IDE. Write access needs approval.
- **Supply chain guard:** before package installs or updates (`npm`,
  `cargo`, `pip`) the agent checks lockfiles and metadata for typosquats,
  known-malicious packages and suspicious scripts, and shows warnings as
  approval cards.

### 8.5 WebFetch

- Fetch URL content with redirects, timeouts, retries and size limits;
  extract readable text, metadata, links, images and tables; Markdown or
  structured output.
- SSRF protection, content-type checks, sanitization, robots and terms
  awareness, and a local cache with TTL and provenance.
- Results appear as tool output and citations in sessions. The Chrome
  Extension can supply authenticated or rendered DOM context when a direct
  fetch is not enough.
- Policy: network and domain allow and deny lists, approvals for sensitive
  domains, audit. Published as `@ingenious/webfetch`.

## 9. Feature: Bots

Local-first AI teammates.

- **Core:** a roster (name, persona, model, workspace folder, approval
  mode, engine, connected apps); bot chat (streaming, tool calls, subagent
  calls, approval cards); bring-your-own engines (third-party CLI agents
  using their existing logins, or a custom binary); a local-first harness
  on `127.0.0.1`; a bot computer (an isolated local VM or container, or
  the host computer only after explicit opt-in); connected apps (500+
  through an integration layer); channels (Work, Personal and project
  channels with their own transcript, instructions, folder, responder
  rules and roster); routines (paused by default, using Scheduled
  semantics); multi-bot rooms (`@Name`, handoff, Auto mode); voice and
  live calls; an audit log; model flexibility.
- **Skills:** procedural memory; creation from experience with approval;
  self-improving revisions; Agent Skills format.
- **Plugins:** manifests with permissions and bounded hooks; install,
  enable, disable and uninstall; integrity verification; a catalogue.
- **Connectors:** messaging platforms (Telegram, Discord, Slack, WhatsApp,
  Signal, email) and app connectors; OAuth or API keys; DM pairing and
  allowlists.
- **Tools:** a typed registry with toolsets; built-in and external tools
  (MCP, integration layer); approval cards; an RPC tool bridge.
- **Messaging gateway:** one local process bridging bots to platforms, with
  routing, continuity, shared slash commands, DM pairing and allowlists.
- **Memory and learning loop:** persistent memory entries, periodic
  nudges, inspectable user profiles, full-text session search and
  cross-session recall.
- **Subagents:** isolated parallel workstreams with configurable provider,
  model and limits.
- **Execution backends:** local, Docker, SSH and remote sandbox, with
  hibernation where supported.

## 10. Feature: Scheduled

A host-owned scheduler that is not bound to a session.

- **Core semantics:** tasks survive restarts; management operations never
  activate a session; only delivery may create or resume a session; tasks
  deliver when the target session is cold or does not exist.
- **Seven timing kinds (authoritative, never silently converted):**
  `after`, `at`, `every`, `daily`, `weekly`, `cron`, `rrule`.
- **Delivery targets:** `session` (reuse an existing session without
  activating it), `new_once` (reserve an id, create on first delivery, then
  reuse), `new` (reserve one per delivery; retries reuse it).
- **Lifecycle:** Active, Paused, Ended; only inactive tasks can be deleted;
  `run_now`; delivery receipts.
- **Catch-up and concurrency:** latest-only catch-up after downtime; at
  least 60 seconds between deliveries of one task; coalescing for
  `session` and `new_once`; parallel runs for `new`, subject to the
  interval.
- **UI and execution:** an Automation Tasks page (list, create and edit,
  pause, resume, run now, delete, history) that works without activating a
  session; tasks run under the background host daemon.
- **Daily Digest template:** summarizes commits, completed work items,
  usage spend and open findings into one daily note.

## 11. Feature: Artifacts

Live, interactive, self-contained web pages built from session context.

- **Publish and live updates:** a page is served at a private URL;
  republishing updates it in place; it is one self-contained page with no
  backend.
- **Versioning:** every publish is a version, with history, restore and
  conflict detection.
- **Privacy and sharing:** private by default; shared by link or with
  specific people; viewer, commenter and editor roles.
- **Comments:** threaded comments; send a comment to Ingenious; `@ingenious`
  mentions.
- **Connectors and templates:** approved MCP connector calls for live data;
  templates for Docs, Slides, Design, Dashboards, Sheets and Whiteboards.
- **Desktop install (optional):** a dedicated window with permission levels.
- **Artifacts screen (no library tabs):**
  - Header "Your Artifacts" and search (`⌘F`).
  - Filters: **Type** (All, Doc, Slides, Sheet, Design, Dashboard, Other)
    and **Anyone** (All, Owned by me, Shared with me).
  - Grid/List switch; sort and options.
  - **New** menu: Doc, Slides, Sheet (beta), Design, More, New folder, Add
    interactive connectors.
  - Card grid with thumbnail, title, opened date and a globe icon for
    shared or public artifacts.
  - Folders: create, rename, delete and move; empty states.

## 12. Feature: Reviewer

Automated AI pull request reviews for personal repositories on GitHub and
GitLab. Tabs: **Config**, **Jobs**, **Memory**.

- **Config:** provider selection and a GitHub App install prompt; a master
  toggle; all or selected repositories; global defaults (AI model,
  thinking effort, PR gate threshold, review style Strict, Balanced,
  Lenient or Roast, a `REVIEW.md` toggle, allowed guideline source
  repositories, skip bot PRs, resolve fixed threads, focus areas, skipped
  branches); per-repository overrides; Save Configuration.
- **Jobs:** a list with repository, linked PR, trigger, status, model and
  timestamp; grouping by PR; filters; a detail with summary, findings,
  diff annotations, metadata (model, duration, cost) and failure
  diagnostics; actions Retry, Re-run, Open PR and Copy logs (redacted).
- **Memory:** entries by type (conventions, architecture, feedback) and
  source (human, resolved threads, `REVIEW.md`); create, edit, delete,
  bulk clear, search and filter; a global or per-repository toggle,
  feedback-loop capture, import sync status and retention limits.
- **Throughput metrics:** time to first review, time to merge and findings
  fixed per week.
- **Out of scope (v1):** organization billing, providers other than GitHub
  and GitLab, inline code editing.

## 13. Feature: Security

A Security Hub and a Security Bot.

- **Sidebar:** Overview, Findings, Threats, Red Teaming, Security Bot,
  Connections, Scans, Sessions.
- **Start Scan:** one-click configuration (repository, branch, scan type);
  it creates a session and fills Findings.
- **Connections:** OAuth or API integrations with external security tools;
  normalized findings; status, last sync and rate limits; audit.
- **Findings and Threats:** severity-filtered lists; a detail view; actions
  "Fix with Ingenious", send to the Security Bot, link a work item,
  dismiss and mark as a false positive.
- **Red Teaming:** adversarial simulations, logged under Threats and
  Findings, gated by policy.
- **Security Bot:** a chat for triage, questions and fix generation, with
  approval cards; available by plan.
- **Plan gating:** Free and Starter see an upgrade banner and a disabled
  input; paid tiers unlock it.
- **Sessions and CVE tracking:** active and past scan and remediation
  sessions; the status of automated CVE remediation PRs.
- **Out of scope (v1):** a full commercial security platform, replacing
  external tools, multi-tenant organization billing.

## 14. Feature: Usage

A tracker for AI coding subscriptions and API spend.

- **Surfaces:** a system tray or menu-bar gauge (coloured by the worst
  metric); a desktop panel; the Usage SideRail view; the web view through
  a paired host; an Android view with a notification summary and widget;
  the CLI `ingenious usage`.
- **Providers:** subscriptions and API accounts of AI coding-agent and
  model services, model gateways, local runtimes and Ingenious-owned
  providers; several accounts per provider; extensible through
  `@ingenious/usage-provider-*` packages.
- **Data shown:** percent-used meters with reset countdowns; dollar
  balances, credits, requests and token counts; history (today,
  yesterday, 7 and 30 days) with per-model breakdowns; a per-account 7D
  and 30D trend chart; a priority board with "burning fast" warnings;
  reset claims with confirmation; notifications at thresholds; a share
  card image.
- **Budget guardrails:** daily, weekly and monthly spend caps, with
  warnings and automatic pause or restriction of agents near or at a cap.
- **Local resource monitor:** VRAM and RAM for local model runtimes, with
  alerts before a local model run would exhaust memory.
- **Honesty rule:** show only provider-reported numbers; no estimates
  except documented exceptions.
- **Privacy:** credentials in the OS encrypted store; data in the app data
  folder; requests go only to provider usage and OAuth endpoints; no
  accounts, analytics or telemetry.

## 15. Feature: Settings

A full-page settings surface with sidebar sections: Preferences,
Appearance, Notifications, Shortcuts, Providers, Models, Extensions,
Projects, Worktrees, Server, **Pairing**, **Remote Control**, Browser,
Experimental, About, Bots, Reviewer, Security, Scheduler, Approvals,
Connected Apps, MCP, Storage, Local API, **Usage**, **Work Sessions**,
**WebFetch**, **Rules & Memory**, **Backup & Export**.

- **Pairing:** connect another device to this machine's Ingenious host. A
  QR code and a copyable link; an expiry countdown; Edit, Refresh and Copy
  link; a network access toggle (loopback by default, explicit opt-in for
  wider access); server running status; a paired devices list with rename
  and revoke.
- **Remote Control:** per-device enable and disable; granted capabilities
  (Chat, Workbench view, Workbench control, Terminal, File operations, Bot
  approvals); an approval policy; audit; revoke.
- **Rules & Memory:** create, edit and toggle global and per-repository
  instructions (`AGENTS.md` style) and personal preferences without
  editing raw files; controls for memory nudges and retention.
- **Backup & Export:** encrypted local backups to a chosen folder or to
  S3-compatible storage (opt-in); full data export (chats, memory,
  artifacts, settings) as Markdown and JSON.
- **Work Sessions:** session defaults, tools and toolsets, skills and
  plugins, memory and nudges, subagents, backends, the messaging gateway,
  context files, approvals and built-in plugins.
- **WebFetch:** network and domain allow and deny lists, cache TTL, size
  limits, SSRF protection, extension-assisted capture, audit.
- **Usage:** thresholds, budget caps, notifications, provider accounts,
  share card defaults.
- **Secrets:** stored in the OS keychain and injected at tool runtime, so
  keys never appear in transcripts; exports redact them.

## 16. Chrome Extension

- **Page context capture:** send page text, a selection, screenshots or DOM
  context to a Chat or Bot session.
- **Browser agent actions:** click, type, navigate, scroll, extract, fill
  forms and wait, all subject to policy.
- **Session binding:** bind a tab to the active Chat session or a Bot
  channel; actions appear in the transcript.
- **WebFetch support:** capture authenticated or rendered DOM for WebFetch
  when a direct fetch is not enough.
- **Approvals:** risky browser actions need approval in the extension or on
  the host.
- **Connected apps and Artifacts:** use the browser session for connector
  actions; save captured data as Artifacts; attach screenshots and
  evidence to findings, threats, reviews or artifacts.
- **Tab grouping and privacy:** group tabs by session or task; domain allow
  and deny lists; field redaction; no passive capture without an action.
- **Pairing:** pairs to the local host through Settings → Pairing.
- **Out of scope (v1):** autonomous purchasing, bypassing permissions or
  CAPTCHAs, headless cloud browsing.

## 17. Android App

A paired companion and remote-control client. **There is no separate
Android backend and no cloud dependency**: it connects to the paired host
over the same protocol as Desktop and Web.

- **Pairing:** scan the host QR code or paste the link; the same token
  flow, expiry and device registry; capability negotiation (Chat,
  Workbench view, Workbench control, Terminal, File operations, Bot
  approvals, Usage).
- **Chat:** the full Chat surface with streaming, stop, regenerate,
  edit-and-branch, the model picker, attachments (files, camera photos),
  voice input; Projects and Recent Chats; cited answers and search modes;
  light Waypoints and Scratchpad; an **offline write queue** for messages
  typed while the host is unreachable.
- **Remote control:**
  - Session control: view active sessions, attach, view the transcript,
    send messages, stop and regenerate, approve and deny cards.
  - Workbench control: file tree, viewer, diffs and review comments;
    terminal view and input when granted; commands and panels; file
    operations need an explicit capability and approval.
  - Bot and Scheduled control: roster, channels and rooms; send messages;
    approvals; list, pause, resume and run tasks now.
  - Screen view: a live view of the host window where enabled, with
    optional input relay.
  - Safety: disabled by default; the host enables per-device capabilities
    and per-action approval; indicators on the host; audit; revoking
    disconnects at once.
- **Notifications and quick actions:** local notifications from paired
  WebSocket events (finished and failed runs, approval needed, usage
  thresholds, schedule completions); share to Ingenious; deep links;
  Glance widgets; voice memos and transcription; biometric lock; an
  offline read-only cache and safe retry.
- **Tech stack:** Kotlin, Jetpack Compose, Material 3, Navigation Compose,
  ViewModel and Flow, Hilt or Koin, OkHttp or Ktor WebSocket, Kotlinx
  Serialization, QR scanning and Android Keystore, Room and DataStore,
  local notifications (no FCM in v1), CameraX, SpeechRecognizer,
  BiometricPrompt, Glance, WorkManager, Gradle Kotlin DSL, Detekt and
  ktlint, JUnit 5, Turbine and MockK, Baseline Profiles.
- **Out of scope (v1):** an embedded Rust engine on Android, full IDE
  editing, a bot computer or remote desktop, autonomous background agents
  without the host, a cloud relay or FCM.

## 18. Marketing website

- **Framework:** Astro.
- **Design:** a clean, minimal theme with shadcn-style components: clear
  typography, generous whitespace, subtle motion, light and dark modes,
  responsive layouts.
- **Content:** product vision and philosophy; feature highlights (Chat,
  Work, Bots, Scheduled, Artifacts, Reviewer, Security, Usage, Settings,
  Pairing, Remote Control, Activity Inbox, Playbooks); a package registry
  browser (manifest, versions, permissions, install command); Android,
  Chrome Extension, Desktop and Web downloads; docs and quickstart;
  contributing and governance; license.
- **Registry and developer sections:** package pages from registry
  metadata; search; version history; install snippets; authoring guides
  for packages, plugins, Playbooks and Agent UI packages.
- **Marketing, SEO and performance:** hero, feature grid, screenshots, a
  comparison of Ingenious's surfaces, roadmap and community; semantic
  HTML, metadata, keyboard navigation and contrast; static generation and
  optimized assets.

## 19. Cross-cutting packages: `ai-elements` and `DotMatrix`

### 19.1 `ai-elements`

Composable agentic interface patterns built in React on the Ingenious
shadcn/ui primitives. Copied in rather than installed opaquely, so the
source is owned, with a consistent step shape.

- **Conversation and thread:** Chat, Message, Prompt Input, Suggestion,
  Checkpoint, Context, Model Selector.
- **Agent steps (trace based):** Trace, Reasoning, Tool, Plan, Task,
  Subagent, Terminal, Stack Trace, Test Results, Queue, Chain of Thought.
- **Output and evidence:** Sources, Inline Citation, File Tree, Code Block.
- **Human in the loop:** Confirmation, Questionnaire.
- **Streaming states:** pending, running, complete, error,
  input-available, output-available, output-error.
- **Integration:** Chat, Bots, Security Bot, Reviewer, Work IDE and
  sessions, Artifacts, Chrome Extension, Android.
- **Distribution:** `@ingenious/ai-elements`; copy in with
  `ingenious add ai-elements/<pattern>`; Apache 2.0.

### 19.2 `DotMatrix`

A tiny 5×5 dot-matrix indicator with 20 state-specific blink patterns.

- **States:** `idle`, `loading`, `thinking`, `streaming`, `searching`,
  `syncing`, `connecting`, `waiting`, `uploading`, `downloading`,
  `listening`, `speaking`, `recording`, `success`, `error`, `warning`,
  `info`, `paused`, `stopped`, `offline`.
- **Behaviour:** pattern, motion and colour; cross-fade on state change;
  inherits `currentColor`; outcome colours can be overridden.
- **API and accessibility:** `state`, `label`, `className`; exports
  `dotMatrixStates` and `DotMatrixState`; a `role="status"` live region;
  the SVG is `aria-hidden`; reduced-motion support.
- **Distribution:** part of `@ingenious/ai-elements`; copy in with
  `ingenious add ai-elements/dot-matrix`; Apache 2.0.

## 20. Developer integration packages: `@ingenious/agent-ui-*`

First-party open-source packages that power Ingenious's own agent
interfaces and let other developers embed Ingenious agent capabilities in
their apps. They follow the open AG-UI, A2UI, MCP Apps and WebMCP
protocols.

| Package | Capability |
| :--- | :--- |
| `@ingenious/chat-ui` | Composable chat primitives (Thread, Message, Composer, ThreadList, ActionBar), slots, headless mode |
| `@ingenious/generative-ui` | Agents render real UI through static component catalogues, A2UI JSON specs or sandboxed MCP Apps |
| `@ingenious/shared-state` | One state layer read and written by agent and UI in real time |
| `@ingenious/hitl` | Agents pause for input, confirmation or edits before acting |
| `@ingenious/frontend-tools` | Register frontend functions the agent can call, with typed schemas |
| `@ingenious/ag-ui` | AG-UI protocol adapter: ordered typed event streams, SSE or Protobuf, survives reloads and device changes |
| `@ingenious/voice-webmcp` | Voice input and output; expose app actions as WebMCP tools and discover host tools |
| `@ingenious/inspector` | A localhost overlay showing threads, agents, events, tool calls, state and learning |
| `@ingenious/agent-ui-kit` | A meta-package bundling the above |

- **Internal use:** powers Chat, Work sessions, Bots, the Security Bot,
  Reviewer, Artifacts, the Chrome Extension and Android. The host exposes
  AG-UI endpoints and renders A2UI and MCP Apps where they apply.
- **External use:** developers install from the Ingenious registry to embed
  chat and agent UI, register frontend tools and shared state, render
  generative UI, connect their own AG-UI agents, expose app actions to
  browser and voice agents through WebMCP, and debug with the Inspector.
- **Stacks:** Ingenious's own UI uses the React versions of these
  packages. External developers get the same React packages and
  framework-agnostic bridges (the protocol, a web component, an iframe
  embed and MCP Apps) for other web frameworks.
- **Security:** sandboxed iframes for MCP Apps; strict origin isolation;
  consent and approval for frontend tools; audit of tool calls and state
  writes.

## 21. Onboarding and first-run experience

- **Zero-config first run:** detect installed third-party CLI agents and
  local model runtimes, import an existing `AGENTS.md` and personal
  rules, pair Desktop and Web automatically, and land in Chat with the
  local repository loaded.
- **Guided pairing:** an optional prompt to enable network access and pair
  a second device.
- **Playbook suggestions:** two or three Solo Playbooks that fit the
  detected tools:
  - **Morning Triage:** summarize overnight runs, pending approvals, usage
    and open findings.
  - **Bug Fix Loop:** reproduce, investigate, patch, test, PR.
  - **Release Notes Generator:** compile changes since the last tag into a
    draft artifact.
  - **Weekly Dependency Audit:** check for vulnerable or outdated
    dependencies.
  - **CVE Patch Sprint:** pull open findings, generate fixes, open PRs.
  - **Incident Diagnosis:** gather logs and metrics, propose a root cause,
    draft a postmortem.

## 22. Non-functional requirements

| Area | Requirement |
| :--- | :--- |
| **Performance** | No UI-thread blocking; batched streaming; virtualized lists; a responsive scheduler; fast artifacts; background usage polling; battery-conscious polling on Android; WebFetch caching and timeouts |
| **Security** | Local first; loopback by default; approvals; secrets in the OS keychain, injected at runtime; audit; short-lived, revocable pairing tokens; extension privacy controls; package signature verification; SSRF protection; secret masking; Android biometric lock and Keystore storage |
| **Reliability** | Durable records survive restarts; crash recovery; no orphan processes; reproducible installs; clear diagnostics; Android offline cache and safe retry |
| **Maintainability** | Modular packages; typed errors; observability; tests accompany fixes |
| **Compatibility** | Desktop on macOS, Linux and Windows; Web in modern browsers with a host; current Android versions; Chromium-based browsers for the extension; SemVer ranges; encoding support; platform keybindings |
| **Open source** | A public registry; inspectable manifests; Apache 2.0 with attribution in `NOTICE`; contributing and governance docs |

## 23. Out of scope

- Organization-level administration and multi-tenant teams
- Intake (forms, email, desk) and team workspace governance
- Login, authentication, SSO and SCIM
- Billing infrastructure beyond plan gating for Security
- Role-based access control and compliance exports or audit trails for organizations
- Air-gapped deployment
- Cloud-hosted bot execution (local first only)
- A public artifact marketplace
- Real-time multiplayer artifact co-editing
- Autonomous financial browser actions
- Cloud headless browsing in v1
- Canvas and node-graph, audio player, JSX preview, persona animation, sandbox, schema display and speech input patterns in `ai-elements` v1
- Dot-matrix sizes other than 5×5
- Cloud sync of usage history; automatic subscription cancellation or purchase
- Multi-tenant user accounts with roles for Chat (local profiles only)
- Cloud sync of search history; cloud-hosted models for Chat (user-provided endpoints only)
- Running the Rust core engine on Android; full IDE editing on Android; a bot computer or remote desktop from Android; autonomous background agents on Android without the host; a cloud relay or FCM push
- A hosted cloud runtime or commercial marketplace for external agent-UI packages

## 24. References

The products, projects and protocols that informed Part I are listed, with
what each informed and its source link, in
[ingenious-2.0-references.md](reference/ingenious-2.0-references.md).

## 25. Final note

Ingenious is one developer's command center: a local-first, open-source
workbench where agents handle repeatable workflows across the whole
software lifecycle and the developer supervises at checkpoints. The
package ecosystem makes every capability (chat, work sessions, bots,
scheduling, artifacts, review, security, usage and agent UI) composable,
inspectable and reusable.

---

# Appendix A — First-release requirements (Draft v0.5)

These are the requirements the shipped agent and web UI were built from.
They stay in force for what they describe unless Part I changes it.
Statements below that Ingenious has no desktop app, or that the web UI is
the only interface, are replaced by Part I §2.

### 1. Summary

Ingenious is a web-native coding harness. Engineers open a project in the browser, give an AI coding agent a task, watch and steer its work live, review the changes, and commit them.

Ingenious ships as a **web UI launched with `npx`**. One command starts Ingenious on the user's machine and opens it in their browser — there is no desktop app or terminal UI to install. Every feature is delivered through the web interface, which keeps the product simple, accessible, and the same on macOS, Linux and Windows.

Ingenious is built in two stages:

1. **First release — Agent + Web UI**
   - **Agent** — the coding agent: it reads and edits code, runs commands in a sandbox, asks for approval when it should, and keeps a durable session history.
   - **Web UI** — a local server started by `npx` that runs the agent, and the browser interface that is the only way to use it: live session view, workspace panel, diff review and git actions.
2. **Later release — Board**
   - A kanban board where every task gets its own isolated workspace and runs in parallel with others, ending in a reviewed, merged pull request.

### 2. Problem

| Problem | Ingenious's answer |
|---|---|
| Terminal-only agents are hard to follow: long scrolling output, no overview of what changed | A browser view that shows every message, tool call, command and diff as it happens, with a changed-files panel |
| Desktop apps must be installed and differ per OS | Nothing to install beyond Node.js: `npx ingenious` and work in the browser, identical on every OS |
| Agents act without enough control or visibility | A sandbox by default, clear approval modes, and inline approval prompts |
| Reviewing and committing agent changes means jumping to other tools | Diff review and git actions in the same page as the session |
| *(Later)* Running several agents at once causes them to collide in one checkout | *(Board)* One isolated worktree per task |

### 3. Goals and non-goals

#### Goals — first release
- **G1** A complete coding agent that can take a task from description to finished change on its own.
- **G2** A web UI that is the single place to run, watch, steer and review the agent.
- **G3** One-command launch (`npx ingenious`) that opens Ingenious in the browser.

#### Goals — later releases
- **G4** A planning-to-merge workflow on a kanban board with parallel, isolated workspaces.
- **G5** An optional hosted team mode.

#### Non-goals
- A desktop application. Ingenious is web-only.
- A terminal UI or editor extension as an alternative way to use Ingenious.
- Training or hosting our own models.
- Replacing the code editor.
- Version control systems other than git.

### 4. Users

| Persona | What they need from Ingenious |
|---|---|
| **Solo engineer** | Hand a coding task to an agent, follow its progress in the browser, and keep only the changes they like |
| **Reviewer** | See exactly what the agent did — commands, edits, reasoning — before accepting it |
| **CI / automation** | Headless runs triggered from scripts or pipelines with machine-readable results |
| *(Later)* **Team** | A shared board and visibility of agent work across members |

### 5. Core workflow (first release)

```mermaid
flowchart LR
    A[npx ingenious] --> B[Open a project folder]
    B --> C[Start a session<br/>describe the task]
    C --> D[Agent works<br/>live view, approvals, steering]
    D --> E[Review changed files<br/>and diffs]
    E -- ask for changes --> D
    E -- accept --> F[Commit / push<br/>optionally open a PR]
```

1. The user runs `npx ingenious`; the browser opens on the Ingenious home page.
2. They pick a project folder (a git repository) or a recent project.
3. They start a session and describe the task, optionally attaching images.
4. The agent works. The user watches live, answers approval prompts, or steers it mid-turn.
5. The changed-files panel shows every file the agent touched with its diff. The user comments or asks for changes in the chat.
6. The user accepts: they ask the agent in the chat to commit, push, and optionally open a pull request. Or they discard the changes.

---

### 6. Features

Priority: **P0** = first release (MVP), **P1** = v1.0, **P2** = later.

#### 6.1 Agent

The agent that does the coding work. It runs on the local server, talks to a language model, and acts on the project through a fixed set of tools.

##### Agent loop — P0
The agent works in turns: it sends the conversation to the model, streams the reply, runs any tools the model asks for, feeds the results back, and repeats until the task is finished. Users can **interrupt** a turn at any point or **steer** it by sending a message while it is running; the agent picks the message up at its next step instead of starting over.

##### Built-in tools — P0
| Tool | What it does |
|---|---|
| **`bash`** | Runs a shell command with a short description of its purpose, and returns output and exit code |
| **`read`** | Reads a text file and returns numbered lines, from an optional start line up to a line limit |
| **`write`** | Creates a file or replaces its whole content; the change shows up as a diff |
| **`edit`** | Replaces exact text in an existing file; the change shows up as a diff |
| **`glob`** | Finds files whose paths match a pattern |
| **`grep`** | Searches file contents with a regular expression and returns matching lines with line numbers |
| **`web_fetch`** | Fetches a web page and returns it as text |
| **`todo_write`** | Records and updates the agent's task list for multi-step work |
| **`ask_user_question`** | Asks the user a question and waits for the answer |

The model can call several tools in one reply; the agent runs them and returns every result before the next request. Each result keeps structured details beside its text, such as the line numbers and total line count of a read, so the UI can present it.

##### Sandbox — P0
Every command the agent runs is confined by an operating-system sandbox on macOS, Linux and Windows. By default the agent can write only inside the project folder (a chat's scratch folder, for a chat, except its read-only `reference/` folder) and has no network access; projects can widen this (for example, allow network for package installs). The current sandbox and writable folders are always visible in the UI.

##### Approval modes — P0
Users choose how much the agent may do without asking:
- **Ask** — approve every edit and command.
- **Auto-edit** — edits apply freely; commands need approval.
- **Full-auto** — everything runs inside the sandbox without prompts.

Approval prompts appear inline in the chat and can be answered "once" or "always for this command".

##### Project instructions (`AGENTS.md`) — P0
Each repository can hold an `AGENTS.md` file (and nested ones in subfolders) describing conventions, commands and do's and don'ts. The agent loads them automatically. `/init` generates a first version by inspecting the repository.

##### Models and reasoning effort — P0
Users pick the model provider, the model and the reasoning effort per session, and can change them from the composer between turns; the next message uses the new choice. The MVP ships Anthropic, DeepSeek, Google, NVIDIA, OpenAI, OpenRouter and Vercel AI Gateway, and the user can add a custom provider by its base URL and API protocol (OpenAI Chat Completions, OpenAI Responses or Anthropic Messages). Providers plug in through adapters, so new providers can be added without changing the agent.

##### Model details — P0
When picking a model, the user sees its context limit and its input and output prices per million tokens. An Advanced section adds its maximum output, its cache read and write prices, and whether it supports tools, images and reasoning effort. These figures come from a catalog that ships with Ingenious, from the provider's own model list where it reports them, and from values the user enters for a custom provider's models; the user's values take priority. Each figure shows its source and date, and a figure Ingenious does not know shows as "Unknown", never as zero or free. Ingenious does not download a catalog in the background.

##### Sessions and resume — P0
Every session is recorded as an append-only log of messages, tool calls and results. Sessions survive server restarts and can be resumed, forked, or replayed for debugging. Each entry records when it happened, and each model request records where it starts and ends, when its first token arrived and the token usage the provider reported, so a session can be measured after the fact. The session row's menu and the composer's `/export` command export a session's transcript as JSON: its messages, tool calls and their results in order, including a session that is still running. The user can undo their last message, with the Undo action under it or the composer's `/undo` command: the message and the agent's reply to it leave the conversation, and the next turn starts from what came before it. A message the agent already acted on, by calling a tool that changes files or runs commands, cannot be undone, nor can one a compaction has summarised, and the action says why.

##### Context management — P1
When a long session approaches the model's context limit, older parts are summarized automatically so the agent can keep working without losing the thread. The user can also compact a session on demand with `/compact` in the composer. The summary is recorded in the session log, so it survives a server restart, and the session carries on from it. A session whose model has no known context limit is never compacted automatically, and the session says so.

##### Image input — P1
Screenshots, mockups and diagrams can be attached to a prompt; the agent uses them as context (for example, "make the page look like this"). An image is attached with the composer's attach button, by dragging it onto the composer or by pasting it, and shows as a removable thumbnail until the message is sent. PNG, JPEG, GIF and WebP images of up to 5 MB each, at most ten a message, are sent; an image that is too large, in another format, or sent to a model known not to read images is refused with a message saying why before anything is sent. The session log names every attached image.

##### Headless mode (`ingenious exec`) — P1
Runs a task without the UI, for scripts and CI pipelines only — it is an automation entry point, not an alternative interface for people. It prints progress, exits with a meaningful code, and can emit a JSON result describing what was changed.

##### MCP tools — P1
Users connect Model Context Protocol servers (local or remote) to give the agent extra tools — databases, issue trackers, documentation. An MCP page in settings adds servers, handles sign-in, and lists available tools. A server's tools are offered from the agent's next request; a server that fails to start is reported on that page, and sessions keep working without it.

##### Subagents — P1
The agent can hand focused jobs (research a module, write tests, investigate a failure) to helper agents that run in parallel and report back, keeping the main session focused. Each helper's tool calls and results are recorded in the session log under the turn that asked for it, the session view names which helper produced each result, and the log can hide helpers' records.

##### Code review command (`/review`) — P1
Reviews uncommitted changes, a commit, or a whole branch and returns prioritized findings without changing any files.

##### Skills — P1
**Skills** are reusable instruction packs the agent loads when relevant (e.g. "release process"). A skill is a folder whose `SKILL.md` gives its name, a description and its instructions. Skills live in the user's skills folder (`~/.agents/skills/`), available to every chat and project and shared with other agents that read that folder, in a project's `.agents/skills/`, and among the skills that ship with Ingenious; a project skill wins over a user skill of the same name. The built-in slide-deck skill writes a `.pptx` from an outline, with speaker notes, using a script run in the sandbox; the agent presents the deck as a result file that opens in the file tab, and a missing script runtime is reported with how to install it. Only each skill's name and description sit in the agent's context until a task matches one; the agent then loads that skill's instructions, and the session log names the skill it loaded. The user can also run a skill by name from the composer as a slash command: its instructions go with the next message. A Skills page in Settings lists the installed skills with their source (user, project or built-in), turns each on or off, opens its files with the file tab's viewers, and deletes one after confirmation; a built-in skill cannot be deleted, and a skill turned off is neither loaded nor offered in the composer. When the user asks, the agent turns the session's work into a skill: it drafts the `SKILL.md` and any scripts and shows them as a diff, and nothing is saved until the user approves, whatever the approval mode; the user chooses whether it goes to their skills folder or the project's. While using a skill, the agent can propose a change to it the same way, shown as a diff under "Update skill <name>"; approving saves the change as a new version, and declining leaves the skill unchanged. Every saved change is kept as a version, outside the skill's own folder so other agents do not read it. The Skills page lists a skill's versions with the date and the session that saved each, compares two of them as a diff, and restores an earlier one, which is saved as a new version so no version is lost.

##### Browser — P1
The agent opens pages in a browser, reads each as its headings, text and numbered controls, and clicks and types by control number; page content is untrusted. The agent's own browser is a headless Chrome, Edge or Chromium already installed on the user's machine, driven over the Chrome DevTools Protocol with a fresh profile per session. A model known to read images can also take a screenshot of the visible page or the whole page; the image reaches the model with the tool result and shows in the tool row, and other models are not offered the tool. With no browser found, the tool result and the UI say how to install one. The user watches the browser live in the workspace panel's Browser tab. **Use my browser** is opt-in and off by default: turned on for one session from its sandbox settings, which warn that the agent then acts with the user's sign-ins, the agent works in a new tab of the user's running Chrome or Edge instead. Each new tab needs the user's approval, in every approval mode, and shows a banner while the agent controls it; the agent cannot list, read or act on any tab it did not open.

##### Hooks — P2
**Hooks** run user scripts before or after tool calls (e.g. format after every edit, block certain commands). Hooks are the user's own files, and they run for helper agents' calls too. A hook script runs under the same sandbox rules as the agent's commands. A file a hook changes after an edit shows in the session as part of that edit. A hook that blocks a call stops it and tells the agent why, and a hook that fails is reported beside the tool's result without stopping the turn.

##### Cloud tasks — P2
Send a task to a remote Ingenious environment, close the laptop, and apply the finished result to the local repository later.

#### 6.2 Web UI

How Ingenious is delivered and used: a local server that owns the agent and projects, and the browser interface that connects to it.

##### `npx` launch — P0
`npx ingenious` downloads the package, starts the server on a free local port and opens the web UI in the default browser. Flags cover the port, host binding and whether to open the browser. Running the same command again updates to the latest version. The only prerequisites are Node.js and git.

##### Host server — P0
A single server process runs the agent and exposes it over HTTP and WebSocket to the web UI. It binds to `localhost` by default. Because state lives in the server, closing the browser tab does not stop a running agent; reopening the page reconnects to it, and several tabs can view the same session.

##### App navigation — P0
A global icon rail on the far left of every page holds the app's sections: Work, Artifacts, Scheduled, Plugins, Sites, Code Review and Settings. A slim top bar above it holds the Ingenious name and the theme toggle. Work opens the projects area and is the only section with the project sidebar, whose Code / Chat toggle switches it between the project list and the Chat list (see Chats); Settings has its own sidebar of settings pages. Scheduled opens the Scheduled chats page. Artifacts, Plugins, Sites and Code Review each open a "coming soon" placeholder page for now, and listing them here does not commit to any feature behind them.

##### Projects and session list — P0
The Work section's sidebar lists recent projects, with the main area empty until one is chosen. An icon in the sidebar's Projects header opens the operating system's folder dialog, titled "Select Project Directory", to open another folder from disk. Each project expands in that sidebar to list its sessions (title and status) so the user can switch between them or resume old ones. A project's first session starts when it is opened with none. Each project row has an icon that starts a new session and a menu to rename the project (its name in Ingenious only), show its folder in the system file manager, or delete the workspace. Deleting asks for confirmation, is refused while one of its sessions is running, and removes the project and its session history from Ingenious without touching the folder on disk. Each session row has icons to pin and archive it and a menu to pin it, rename it, fork it, copy its id, open the project folder in the system file manager, VS Code or a terminal, or archive it. Pinned sessions stay at the top of the project's list. Forking starts a new session with a copy of the conversation so far, the same model and the same approval mode. Archiving hides a session under the project's Archived group, from where it can be restored; a running session can be neither forked nor archived. From the composer, `/search` or Ctrl+P (⌘P on a Mac) opens one search over the open project's files and the user's sessions and chats: choosing a file inserts its path into the message, and choosing a session opens it. It lists a limited number of matches of each kind, so it stays quick with many files and sessions. The project menu can also start a session in its own git worktree, on a new branch and outside the project's folder, so its edits never touch the working copy (see Board, Isolated workspaces); the session shows the worktree's folder, can show it in the system file manager, and once done its worktree can be removed while its branch keeps the commits.

##### Chats — P1
A chat is a session with no project, for questions, planning, documents and one-off scripts that belong in no repository. A toggle at the top of the Work sidebar switches between Code (the project list) and Chat (the Chat list) and remembers the choice. The Chat list's new-chat icon starts a chat, whose agent works in a scratch folder Ingenious creates for it in Ingenious's own data folder; that folder is the agent's only writable folder, and the session's sandbox indicator shows it. In a chat, the workspace panel's files and terminal open in the scratch folder, so the agent's documents open in the file viewers; a chat has no git status, Changes entry or git actions, and loads no `AGENTS.md`. Each chat row can be pinned, renamed, archived or deleted like a session; pinned chats stay at the top, and archiving hides a chat under the Chat list's Archived group, from where it can be restored. Deleting a chat asks for confirmation, is refused while the chat runs, and removes its scratch folder. Move to project, in a chat row's menu, asks for a parent folder and a name for a folder that does not exist yet; the scratch folder moves there, becomes a git repository and opens as a project whose session is the chat, its history kept. It is refused while the chat runs. A chat's agent can present its result files: each one, which must lie inside the scratch folder, shows as a card with its name and type icon under the agent's reply, and choosing a card opens the file's tab. A chat's composer has a quick-answer toggle, off by default: with it on, the next message goes to the model with no tools, for a fast reply with no tool calls, and the toggle turns itself off once the message is sent.

Chat folders group chats under shared instructions, for recurring kinds of work such as a client, a course or a market. The Chat list has a new-folder action; a folder has a name and an instruction text, and its own new-chat icon. Every chat started in a folder begins with the folder's instruction in its system prompt, and editing the instruction affects only chats started afterwards. A folder can also hold reference files, added and removed in its dialog; each new chat in it gets copies of them in a `reference/` folder of its scratch folder, which the agent can read but not change, and changing the folder's files affects only chats started afterwards. A chat's menu moves it into a folder or out of one ("No folder"); moving only groups the chat, and it keeps the instruction and reference files it started with.

##### Scheduled chats — P1
The rail's Scheduled section lists schedules, so recurring work does not need the prompt retyped. A schedule has a name, a prompt, a timing rule (once after a delay, once at a set time, at a fixed interval, daily, weekly, a standard five-field cron expression, or an iCalendar recurrence rule, with times of day in the user's local time zone; a value its kind does not accept is refused, never converted to another kind), a model and an optional chat folder, and the page shows each schedule's next run time. At each due time Ingenious starts a new chat in Full-auto approval mode inside the sandbox and sends the prompt: nobody is there to approve, so the sandbox, not prompts, is the guard. A schedule runs one run at a time; a run that falls due while the previous one is still going is skipped and recorded as skipped. Each schedule keeps a history of its runs with their status, duration, a link to the run's chat and the result files the run presented. A run that falls due while Ingenious is not running starts once when Ingenious next starts, however many times were missed, and the history says it ran late, with the time it was due; a paused schedule does not catch up. Schedules can be paused, resumed, run now, edited and deleted: Resume computes the next run from now, Run now is refused while a run is going, and deleting asks for confirmation and keeps the chats its runs created. Schedules do not run while Ingenious is stopped.

##### Live session view — P0
The agent's work streams into the browser as it happens: messages (rendered markdown and code), each tool call with its input and output, command output as it prints, and diffs as files change. Long sessions stay fast, and a dropped connection reconnects without losing or duplicating output.

Each turn has a status row: while running it shows the elapsed time; once finished it reads "Completed in", "Failed" or "Stopped", after a title that names the kinds of work the turn did, most frequent first, such as "Ran commands and read files", or "Analysis completed" when it called no tool. A turn that completed normally folds its work under that row, leaving the user's message and every reply visible; a failed or stopped turn stays open. Within a turn, the model's reasoning, tool calls and injected context form groups, and each reply ends a group. An open turn shows one row per item: the tool's name and a short detail (a command's description, a file name as a link that opens the file in the workspace panel), or the first line of a reasoning block. Each row opens on its own: a command shows its folder, command, output and a copy button; a read shows the file's lines with line numbers, syntax highlighting, wrap and copy, showing only the first and last four lines of a long file until expanded; reasoning shows its full text. Every tool row has an Inspect action that opens the call in the Trajectory view. A failed turn shows a red row with the error and its code. Under each reply are copy, rating and share actions and the turn's token usage. Below the composer, a line shows the session's turns and steps, output speed, total tokens, cache hit rate and how much of the model's context window is in use.

##### Composer — P0
A row above the box shows the open project at the left, with a menu to move to a recent project, and the current branch and status at the right. The message box is for prompts, with slash commands (`/init`, `/model`, `/review`…), file mentions (`@path` with autocomplete), and a stop button while the agent is running. Typing `/` opens a palette of the commands; one that does not apply to the session, such as a command that would start a turn while one is running, is dimmed and cannot be chosen, and choosing a command runs it rather than sending its text to the agent as a message. The palette also lists the session's skills that are turned on, with their descriptions; choosing one runs it with the next message (see Skills). Inside the box, the session's approval mode sits at the left and its model and reasoning effort at the right, next to the send button. When the project defines agents (see Plugin architecture), a menu beside the approval mode lists them, with the default agent and any agent file that could not be read; choosing one makes the session act as it from the next request, with its instructions and only the tools it names, and each turn names the agent it ran as. An agent that names a tool the session does not have is refused with a message naming the tool. Messages sent during a turn steer the agent.

##### Approvals in the UI — P0
Approval requests appear as cards in the session with the exact command or edit, and Approve / Deny / Always-allow actions. The current approval mode is shown in the composer and can be changed there. A warning appears above the chat only when commands are not sandboxed.

##### Workspace panel — P0
A panel next to the chat, opened and closed from the session header. It starts collapsed. Opened, it shows a Start page with entries for Workspace files, Code review and changes, New terminal, Preview, Browser and Session log. Choosing an entry opens it as a tab in the Start page's place, each tab has its own close button and a menu to close it, the other tabs or those to its right, a new-tab button brings the Start page back, and closing the panel's last tab collapses the panel, which reopens on the Start page. The panel can be split into two side-by-side panes, each with its own tabs and file tree; tabs can be dragged to reorder them, move them between panes or split a pane, or dragged clear of the panel to float over the page, where they can be moved, resized and sent back. It can also be made fullscreen or collapsed. Each session remembers its panel across reloads, and terminals reconnect to their running shells.
- **File tab:** the file's full path, with a choice of how to show it (rendered Markdown, code with line numbers, plain text, an image or PDF with zoom, an HTML page running in a sandbox, a spreadsheet for Excel, CSV and TSV files, or a PDF conversion of a Word or PowerPoint file, which warns of fonts this computer lacks), a reload button, automatic refresh when the file changes, an action to open it in any installed app that handles its type or show it in the file manager, and a toggle for the project file tree beside it. Opening a file that already has a tab selects that tab.
- **Workspace files:** the project's folder and its file tree, listed one folder at a time; choosing a file opens its file tab.
- **Changes:** the changed files and their diffs (see below).
- **Terminal:** an interactive terminal in the project folder, choosing among the installed shells and remembering the choice. Its tab is named after the shell and can be renamed by double-clicking it.
- **Preview:** a web app one of the session's commands started, shown from its port through the Ingenious server on `localhost` only, with an address bar for the port, a reload button and an action to open it in a new browser tab. Only ports the session's own commands opened are shown. After starting a web server, the agent can open this tab on its port itself (the `preview_open` tool); a port with nothing listening is a tool error, and the tool's row in the chat links to the tab.
- **Browser:** the agent's browser, streamed live as it works, with its address in a read-only address bar. It opens when the agent first uses the browser; closing it stops only the stream, not the agent or its browser. Take control lets the user sign in or pass a check on the page: the agent's browser tools wait, the user's clicks and keys go to the page, and Hand back resumes the agent from the page as the user left it. The session log records both.
- **Session log:** the session's recorded events, as a raw list grouped by turn and step or as the chat's own parts (messages, each turn's process, each step's reasoning and response, and its tool calls in a group). Each record shows its index, type, turn and step, time and data; types can be filtered, groups folded and older records loaded. Selecting a record shows its raw data and marks its place in the chat, and an element picked in the chat selects its record.

##### Changed files and diff review — P0
A panel listing every file changed in the session, with unified or side-by-side diffs. The user can revert a single file or all changes, or select lines and send a comment about them to the agent.

##### Git actions — P0
The row above the composer shows the current branch and status. The chat window has no buttons for git changes: the user asks the agent in the chat to create a branch, commit or push.

##### Settings — P0
Appearance (light, dark or following the system), model providers and API keys, default model and effort, default approval mode and sandbox rules, the GitHub connection, a Projects page and a Skills page (see Skills), each on its own page. The Projects page lists every project the user has opened with its path and when it was last opened, opens a project from its row, and marks a project whose folder is no longer on disk instead of hiding it. A Server page names the server's version, the folder its data lives in and the address the web UI is connected to, and opens without any session or provider set up. For each provider the user can change the base URL and choose which models to offer, including from the list the provider reports. For a custom provider's models, the user can enter the details Ingenious cannot look up. Each connected provider shows whether its key is good: green after a successful save or a passing key test, red after a failed test. Showing this makes no request to the provider. No provider is configured by default: a session cannot start until the user configures at least one, and the agent makes no model call before then. A key set through the provider's environment variable counts as configured.

##### Typed API — P0
All data exchanged between server and browser is defined once in the backend and generated as TypeScript types for the frontend. CI fails if they drift apart.

##### Onboarding — P1
A first-run guide: check prerequisites, add a model provider, open a project, run a first task. It names what is still missing before the first task, adds a provider key and opens a project without leaving the page, and once dismissed does not come back on its own.

##### Trajectory view — P1
The session page has three tabs: Chat (the live session view, shown by default), Trajectory and Statistics. Trajectory lists everything that happened in the session as a ledger grouped by turn and step: user messages, model replies, tool calls and their results. Each row shows its kind, a preview, its duration and its token usage. Turns and tool calls can each be folded, and a search box filters the rows. A timeline above the ledger draws each row as a bar from its start to its end, with a model reply split into the wait for its first token and its generation. Dragging across the timeline dims the ledger rows outside that range and scrolls to the rows inside it, and the timeline can be zoomed and panned. Selecting a row opens an inspector beside the ledger with tabs for a Summary, the Payload (the call's arguments), the Result (the structured value and the exact text the model received), the tool's Schema, and Timing (start time and duration), plus a link to the reply that made the call. Long sessions open at their latest rows and load older ones on demand. While the agent runs, the ledger follows new rows until the user scrolls up.

##### Session usage and cost — P0
The session view shows the tokens the session has used so far, as reported by the provider, and its estimated cost based on the model's prices. The cost is labelled as an estimate; when a price is unknown, only the tokens are shown. Usage is saved with the session and survives a server restart.

##### Session statistics — P1
The Statistics tab shows one row per turn, which expands into one row per step. Each row shows what started the turn, the tools the step called, context size, output tokens, cache hit rate, time to first token, model time, tool time, output speed and total time, with a bar that splits the total into waiting, generation, tool time and the rest. A totals row covers the whole session even when only part of its history is loaded. Switches show the change in context size since the previous step and choose whether a turn's context is its last step's or the sum of its steps. A figure whose inputs were not recorded shows a dash with the reason instead of an estimate.

##### Pull requests — P1
Open a pull request from the session with a generated title and summary, and see its status.

##### Agent presets — P1
Named combinations of model, effort, approval mode and extra instructions, chosen when starting a session.

##### Browser notifications — P1
Notifications when the agent needs approval, finishes, or fails, so users can work in other tabs.

##### Plugin architecture — P1
Core capabilities — models, tools, sessions, file system, shell — are defined as interfaces with swappable implementations. New model providers, tools or sandbox backends are added as plugins without touching the core. A plugin tool appears in the agent's tool list, needs approval like a built-in tool and runs inside the same sandbox; a plugin that fails to load leaves the agent working with its built-in tools. A model provider added as a plugin has its models appear in the model catalogue, and the providers already there keep working unchanged. MCP servers and plugins can be reloaded from Settings without restarting the server: a changed one is used from the agent's next request, and one that fails to reload is reported while its previous version stays in use. A project can define its own agents, each a Markdown file in the project's `.agents/agents/` that gives the agent's name, a description, the tools it may use and its instructions, so an agent travels with the repository; opening the project finds its agents, and a file that cannot be read as an agent is reported with the reason.

##### Open in editor — P1
A button that opens the project or a file in the user's own editor, for when they want to change something by hand.

##### Session sharing — P2
Share a read-only live link to a session so a teammate can watch an agent work. The link shows the session's history and live events without the controls that would change it, cannot send a message or answer an approval, and can be revoked, which closes it for anyone watching.

##### Remote execution — P2
Run a project on another machine (over SSH) or in a container instead of locally, with the same UI. A session that ran on another machine keeps a copy of its log here and can be resumed on this machine with the same history.

##### Languages — P2
The UI can be translated; English first.

#### 6.3 Board (later release)

A kanban workflow added after the Agent and Web UI are stable. It builds on the same agent, sessions and UI. Priorities here apply within the Board release.

| Feature | Description | Priority in Board release |
|---|---|---|
| **Tasks and board** | Tasks with title, description and attachments on a board with columns Backlog, In Progress, In Review, Done, Cancelled; drag-and-drop and filters | Must |
| **Isolated workspaces** | Starting a task creates a git worktree on its own branch, so tasks don't collide with each other or the user's checkout; cleaned up automatically | Must |
| **Parallel tasks** | Several tasks run at once, each with its own agent session, terminal and dev server | Must |
| **Review and merge** | A task's changes are reviewed in the existing diff view; approval opens and can merge a PR | Must |
| **Multiple attempts** | Retry a task with a different model or effort and compare attempts | Should |
| **Subtasks** | Break a task into subtasks manually or by asking the agent | Should |
| **Built-in browser preview** | Embedded preview of the task's dev server with element inspection and device sizes | Should |
| **Pluggable agents** | Drive a workspace with a third-party command-line coding agent through an adapter | Could |
| **Task API (MCP)** | A built-in MCP server so agents can read, create and update tasks | Could |
| **Teams and cloud** | Organizations, members, sign-in, shared boards syncing in real time | Later |
| **More git hosts** | GitLab and Azure Repos in addition to GitHub | Later |

---

### 7. Non-functional requirements

| Area | Requirement |
|---|---|
| **Install** | `npx ingenious` starts the server and opens the browser in under 30 s on a warm cache; nothing else to install besides Node.js and git |
| **Browsers** | Latest two versions of Chrome, Edge, Firefox and Safari; usable on tablet and phone screens |
| **Performance** | Streamed output appears in the UI < 200 ms after the model emits it; a session with thousands of steps scrolls smoothly; the Browser tab shows a page change within 500 ms |
| **Security** | Server listens on `localhost` only unless the user opts in; agent commands run sandboxed; secrets never reach the browser; API keys stored encrypted; destructive git operations require confirmation; the agent works in the user's own browser only when they turn it on, in tabs they approve |
| **Reliability** | Sessions resume after a server restart; the browser reconnects without losing output |
| **Privacy** | All data stays on the user's machine; telemetry is opt-in |
| **Platforms** | macOS, Linux, Windows (WSL acceptable for MVP) |
| **Quality** | Unit and integration tests per module, browser end-to-end tests for core flows, type-drift checks in CI |

### 8. Architecture (first release)

```mermaid
graph TB
    NPX[npx ingenious] -->|starts| API
    NPX -->|opens| Web
    Web[Web UI in the browser<br/>React + TypeScript]
    subgraph Host["Local server (Rust)"]
        API[REST + WebSocket API]
        Proj[Project & session service]
        Agent[Agent<br/>loop, tools, sandbox]
        Git[Git / GitHub service]
        Ev[Event service<br/>live updates]
    end
    DB[(SQLite)]
    Log[(Session logs)]
    LLM[Model providers]

    Web --> API
    API --> Proj & Agent & Git & Ev
    Agent --> LLM
    Agent --> Log
    Proj & Ev --> DB
```

- **Backend:** Rust, with modules `server`, `agent`, `services`, `git`, `db`, `api-types`, `utils`. The server binary is `ingenious-server` and the default database is `ingenious.db`. The Board release adds a `board` service and a worktree manager.
- **Frontend:** React and TypeScript single-page app, served by the local server.
- **Distribution:** one npm package (`ingenious`) that bundles prebuilt server binaries for macOS, Linux and Windows plus the built web UI. The `npx` entry script picks the right binary, starts it and opens the browser. No desktop app is built or shipped.

### 9. Release plan

| Phase | Scope | Exit criteria |
|---|---|---|
| **0 — Foundation** | Backend workspace, `npx` launcher, Agent running one session, web chat streaming it | `npx ingenious` opens the browser, and a prompt there edits a file and the diff appears |
| **1 — MVP** | All P0 features (Agent + Web UI) | A user completes a real coding task end to end — prompt, approvals, review, commit, push — without leaving the browser |
| **2 — v1.0** | All P1 features | The team uses Ingenious daily to build Ingenious |
| **3 — Board** | Section 6.3 | Several tasks run in parallel in isolated worktrees and end as merged PRs |
| **4 — Cloud** | P2 features and team mode | A team shares projects and boards across machines |

### 10. Success metrics (first release)

| Metric | Target |
|---|---|
| Sessions whose changes the user commits | ≥ 60% |
| Time from `npx ingenious` to first agent response for a new user | < 5 minutes |
| Sessions interrupted by a UI or connection error | < 1% |
| Weekly active users returning the following week | Tracked; trending up each release |

### 11. Risks and open questions

| # | Item | Mitigation / notes |
|---|---|---|
| R1 | Sandboxing on Windows | WSL for MVP |
| R2 | Agent changes that look right but don't work | The terminal in every session makes it quick to run tests before committing |
| R3 | Exposing the server beyond `localhost` by mistake | Off by default; explicit flag plus an access token when enabled |
| R4 | The agent acting with the user's sign-ins in their own browser | Use my browser is off by default and set per session; each tab needs approval and shows a banner; other tabs are out of the agent's reach |
| Q1 | Final name for the headless command (`ingenious exec`) | Settled: `ingenious exec`. |
| Q3 | Hosted offering: Ingenious Clan-hosted, self-host only, or both | |

### 12. Glossary

| Term | Meaning |
|---|---|
| **Project** | A git repository opened in Ingenious |
| **Session** | One conversation with the agent in a project, with its full history of messages, tool calls and changes |
| **Turn** | One round of the agent working in response to a message |
| **Step** | One model request within a turn, plus the tool calls it makes |
| **Approval mode** | How much the agent may do without asking the user |
| **Agent preset** | A named set of model, effort, approval mode and instructions |
| **Task** *(Board)* | A unit of work on the board |
| **Workspace** *(Board)* | An isolated git worktree and branch created for a task |
