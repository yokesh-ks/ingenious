// The nine SideRail areas (PRD 2.0 §6.1), in the app's order. The landing
// page lists them; each also has its own page.

export interface Area {
  slug: string;
  name: string;
  summary: string;
}

export const areas: Area[] = [
  {
    slug: "chat",
    name: "Chat",
    summary:
      "A private answering engine and conversations with your projects, local or hosted models and cited sources.",
  },
  {
    slug: "work",
    name: "Work",
    summary:
      "Your work items, repositories and an IDE, with agent sessions that run on their own Git worktrees.",
  },
  {
    slug: "bots",
    name: "Bots",
    summary:
      "Local-first AI teammates with their own skills, tools, connected apps, channels and routines.",
  },
  {
    slug: "scheduled",
    name: "Scheduled",
    summary:
      "Automation the host runs on a timer, even with the window closed, with a receipt for every run.",
  },
  {
    slug: "artifacts",
    name: "Artifacts",
    summary:
      "Live, self-contained web pages built from a session, versioned and private until you share them.",
  },
  {
    slug: "reviewer",
    name: "Reviewer",
    summary:
      "Automated reviews of your pull requests on GitHub and GitLab, with the style and gate you set.",
  },
  {
    slug: "security",
    name: "Security",
    summary:
      "A security hub that scans your code, collects findings from your tools and proposes fixes.",
  },
  {
    slug: "usage",
    name: "Usage",
    summary:
      "What your AI subscriptions and API keys have used and cost, with budgets that warn before you go over.",
  },
  {
    slug: "settings",
    name: "Settings",
    summary:
      "Providers, models, pairing, remote control, rules and memory, and backups, in one place.",
  },
];
