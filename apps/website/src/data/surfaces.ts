// Where Ingenious runs (PRD 2.0 §2). Every surface talks to the same host
// over one protocol.

export interface Surface {
  name: string;
  summary: string;
}

export const surfaces: Surface[] = [
  {
    name: "Desktop app",
    summary:
      "The native workbench. It runs the host on your machine and keeps agents, schedules and jobs going when the window is closed.",
  },
  {
    name: "Web app",
    summary:
      "The same interface in your browser, connected to a host you have paired.",
  },
  {
    name: "Android app",
    summary:
      "A paired companion for chat, approvals, notifications and remote control while you are away from your desk.",
  },
  {
    name: "Chrome extension",
    summary:
      "Sends a page, a selection or a screenshot to a session, and lets agents act in the browser with your approval.",
  },
  {
    name: "CLI and package registry",
    summary:
      "The ingenious command finds, installs, verifies and publishes the packages every capability is built from.",
  },
];

// What works across every area (PRD 2.0 §6.2, §15, §21).
export const everywhere: Surface[] = [
  {
    name: "Activity Inbox",
    summary: "One list for approvals, finished and failed runs, reviews, scans and budget alerts.",
  },
  {
    name: "Pairing",
    summary: "Connect a phone, a browser or another computer to your host with a QR code or a link.",
  },
  {
    name: "Remote Control",
    summary: "Watch and steer work on your host from a paired device, within the permissions you grant.",
  },
  {
    name: "Playbooks",
    summary: "Ready-made routines such as a morning triage or a bug fix loop, matched to your tools.",
  },
];
