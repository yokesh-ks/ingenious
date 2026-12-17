// The nine SideRail areas (PRD 2.0 §6.1), in the app's order. The landing
// page lists them, and each has its own page under /features/ (#599).

export interface Point {
  title: string;
  text: string;
}

export interface Area {
  slug: string;
  name: string;
  summary: string;
  // The opening line of the area's own page.
  lead: string;
  // What the area does, from PRD 2.0 §7 to §15.
  points: Point[];
}

export const areas: Area[] = [
  {
    slug: "chat",
    name: "Chat",
    summary:
      "A private answering engine and conversations with your projects, local or hosted models and cited sources.",
    lead: "A private answering engine and a place for conversations, with your own projects, models and sources.",
    points: [
      {
        title: "Conversations and projects",
        text: "Start a chat or a project, and keep projects with shared instructions, a default model and files. Messages stream, and you can stop, regenerate, or edit a message to branch the conversation. Markdown, code and maths render in place.",
      },
      {
        title: "Answers with sources",
        text: "Pick Speed, Balanced or Quality search, and choose the sources: the web, discussions or academic papers. Answers cite where each claim came from, and private web search runs through SearXNG.",
      },
      {
        title: "Your models",
        text: "Use local models through Ollama, or hosted providers such as OpenAI, Anthropic, Google Gemini and Groq. Each chat can override the model and its thinking effort, and the model statistics show tokens and latency.",
      },
      {
        title: "Waypoints and the scratchpad",
        text: "Waypoints are personal spaces with their own instructions and context. The scratchpad keeps versioned notes and can turn one into a Work wiki page or an Artifact.",
      },
      {
        title: "Private by design",
        text: "History stays on your machine, keys live in the operating system's keychain, and secrets are masked in what you see.",
      },
    ],
  },
  {
    slug: "work",
    name: "Work",
    summary:
      "Your work items, repositories and an IDE, with agent sessions that run on their own Git worktrees.",
    lead: "Your work items, repositories and an IDE, with agent sessions that do the work on their own Git worktrees.",
    points: [
      {
        title: "Work tracking",
        text: "Track work items with views, filters, custom properties, epics and relations, alongside milestones, a wiki, dashboards and a timesheet. Everything is personal: there is no intake queue to manage.",
      },
      {
        title: "Repositories and the IDE",
        text: "Each repository has an embedded workbench with a file tree, a file viewer, a terminal and search. Several repositories can share one workspace, with search and agent context across them.",
      },
      {
        title: "Agent sessions",
        text: "A session is durable: it keeps its history, can be resumed, and works on its own Git worktree. Sessions use tools, skills, plugins, subagents and your project's AGENTS.md, and ask before risky steps.",
      },
      {
        title: "Plan first, then build",
        text: "Plan Mode keeps an agent read-only until you agree with its plan. Build Mode lets it write files and run commands, within your policy rules.",
      },
      {
        title: "Checkpoints",
        text: "Ingenious snapshots the working tree before a session, so you can compare, diff and restore any point on the timeline without touching your own Git commits.",
      },
      {
        title: "WebFetch",
        text: "Agents fetch pages with size limits, redirect handling and protection against reaching private network addresses, and cite what they read.",
      },
    ],
  },
  {
    slug: "bots",
    name: "Bots",
    summary:
      "Local-first AI teammates with their own skills, tools, connected apps, channels and routines.",
    lead: "Local-first AI teammates with their own skills, tools, connected apps, channels and routines.",
    points: [
      {
        title: "A roster of teammates",
        text: "Give each bot a name, a persona, a model, a workspace folder and an approval mode. Bots run locally, and can use a third-party command-line agent you already use with its existing sign-in.",
      },
      {
        title: "Channels and rooms",
        text: "Bots work in Work, Personal and project channels, each with its own transcript, instructions and folder. Several bots can share a room, mention each other and hand work over.",
      },
      {
        title: "Skills that grow",
        text: "Bots keep procedural skills in the open Agent Skills format. They can propose a new skill from experience, and you approve it before it is kept.",
      },
      {
        title: "Tools, plugins and connectors",
        text: "Tools come from a typed registry, MCP servers and plugins with declared permissions. Connectors reach messaging platforms such as Telegram, Slack and email, with allow-lists for who may message a bot.",
      },
      {
        title: "Routines and memory",
        text: "Routines run on the Scheduled engine and start paused. Bots keep memory you can inspect, and can search past sessions to recall what was decided.",
      },
    ],
  },
  {
    slug: "scheduled",
    name: "Scheduled",
    summary:
      "Automation the host runs on a timer, even with the window closed, with a receipt for every run.",
    lead: "Automation the host runs on a timer, even with the window closed, with a receipt for every run.",
    points: [
      {
        title: "Seven ways to time a task",
        text: "Run a task after a delay, at a time, every interval, daily, weekly, on a cron expression or on a recurrence rule. Ingenious keeps the timing you chose and never converts it silently.",
      },
      {
        title: "Runs without the window",
        text: "The background host runs scheduled tasks when the app is closed, and tasks survive restarts. Managing a task never starts a session; only a delivery does.",
      },
      {
        title: "Where results go",
        text: "A task can deliver into an existing session, into one session it creates on first run, or into a new session each time.",
      },
      {
        title: "Receipts and catch-up",
        text: "Every delivery leaves a receipt. After downtime a task catches up once, with the latest run, and one task never delivers more than once a minute.",
      },
      {
        title: "A daily digest",
        text: "A ready-made template sums up commits, finished work items, usage spend and open security findings in one daily note.",
      },
    ],
  },
  {
    slug: "artifacts",
    name: "Artifacts",
    summary:
      "Live, self-contained web pages built from a session, versioned and private until you share them.",
    lead: "Live, self-contained web pages built from a session, versioned and private until you share them.",
    points: [
      {
        title: "Publish from a session",
        text: "An agent turns session context into a page: a document, slides, a sheet, a dashboard or a design. Publishing again updates the same page in place.",
      },
      {
        title: "Every version kept",
        text: "Each publish is a version you can look back at and restore, and Ingenious detects when two changes conflict.",
      },
      {
        title: "Private until shared",
        text: "A page starts private. Share it by link or with named people as a viewer, a commenter or an editor.",
      },
      {
        title: "Comments that reach the agent",
        text: "Readers leave threaded comments, and a comment can be sent to Ingenious to act on.",
      },
      {
        title: "Live data",
        text: "Pages can call connectors you approve for live data, and open in their own window on the desktop.",
      },
    ],
  },
  {
    slug: "reviewer",
    name: "Reviewer",
    summary:
      "Automated reviews of your pull requests on GitHub and GitLab, with the style and gate you set.",
    lead: "Automated reviews of your pull requests on GitHub and GitLab, with the style and gate you set.",
    points: [
      {
        title: "Configure once",
        text: "Choose the repositories, the model, the thinking effort and the review style: Strict, Balanced, Lenient or Roast. Set a gate threshold, skip bot pull requests and branches, and override any of it per repository.",
      },
      {
        title: "Jobs you can inspect",
        text: "Each review is a job with its pull request, trigger, status and model. A job shows its summary, findings, notes on the diff, duration and cost, and can be retried or run again.",
      },
      {
        title: "Review memory",
        text: "Reviewer remembers your conventions, architecture notes and feedback, from you, from resolved threads and from a REVIEW.md file, so it stops repeating comments you have answered.",
      },
      {
        title: "Throughput",
        text: "Weekly metrics show time to first review, time to merge and how many findings were fixed.",
      },
    ],
  },
  {
    slug: "security",
    name: "Security",
    summary:
      "A security hub that scans your code, collects findings from your tools and proposes fixes.",
    lead: "A security hub that scans your code, collects findings from your tools and proposes fixes.",
    points: [
      {
        title: "Scan in one step",
        text: "Pick a repository, a branch and a scan type to start a scan. It runs as a session and fills the findings list.",
      },
      {
        title: "Findings and threats in one place",
        text: "Connect the security tools you use, and their findings arrive in one normalized list you can filter by severity.",
      },
      {
        title: "Fix with Ingenious",
        text: "From any finding, start a fix, send it to the Security Bot, link it to a work item, or dismiss it as a false positive.",
      },
      {
        title: "The Security Bot",
        text: "A chat for triage and questions that can write a fix, with an approval card before anything changes.",
      },
      {
        title: "Red teaming and CVEs",
        text: "Adversarial simulations run only when policy allows, and automated pull requests for known vulnerabilities are tracked to the end.",
      },
    ],
  },
  {
    slug: "usage",
    name: "Usage",
    summary:
      "What your AI subscriptions and API keys have used and cost, with budgets that warn before you go over.",
    lead: "What your AI subscriptions and API keys have used and cost, with budgets that warn before you go over.",
    points: [
      {
        title: "Every account in one view",
        text: "Track subscriptions and API accounts for coding agents, model services, gateways and local runtimes, with several accounts per provider.",
      },
      {
        title: "The numbers providers report",
        text: "See percent-used meters with reset countdowns, balances, credits, requests and tokens, and history by day, week and month with a breakdown by model. Ingenious shows only what the provider reports, not estimates.",
      },
      {
        title: "Budget guardrails",
        text: "Set daily, weekly and monthly caps. Ingenious warns as you approach one, and can pause or restrict agents when you reach it.",
      },
      {
        title: "Wherever you look",
        text: "Usage shows in the tray or menu bar, the app, the web app, on Android and from the command line with ingenious usage.",
      },
      {
        title: "Kept private",
        text: "Credentials stay in the operating system's encrypted store, and requests go only to the providers' own usage endpoints.",
      },
    ],
  },
  {
    slug: "settings",
    name: "Settings",
    summary:
      "Providers, models, pairing, remote control, rules and memory, and backups, in one place.",
    lead: "Providers, models, pairing, remote control, rules and memory, and backups, in one place.",
    points: [
      {
        title: "Pairing",
        text: "Connect another device to your host with a QR code or a link that expires. The host listens only on your own machine until you turn on network access, and you can rename or revoke any paired device.",
      },
      {
        title: "Remote Control",
        text: "Grant each paired device only what it needs: chat, viewing or controlling the workbench, the terminal, file operations or bot approvals. Every action is recorded.",
      },
      {
        title: "Rules and memory",
        text: "Write global and per-repository instructions and personal preferences without editing files by hand, and decide how long memory is kept.",
      },
      {
        title: "Backup and export",
        text: "Make encrypted backups to a folder or to S3-compatible storage, and export chats, memory, artifacts and settings as Markdown and JSON.",
      },
      {
        title: "Secrets",
        text: "Keys live in the operating system's keychain and are injected only when a tool runs, so they never appear in a transcript or an export.",
      },
    ],
  },
];
