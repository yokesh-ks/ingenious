import { t } from "@/i18n";

export function botStateLabel(state: string): string {
  switch (state) {
    case "working":
      return t("bots.state.working");
    case "waiting":
      return t("bots.state.waiting");
    case "offline":
      return t("bots.state.offline");
    default:
      return t("bots.state.idle");
  }
}

export const botStateTone: Record<string, string> = {
  working: "bg-live",
  waiting: "bg-decide",
  offline: "bg-ink-faint",
  idle: "bg-done",
};

export function auditActionLabel(action: string): string {
  switch (action) {
    case "tool_call":
      return t("bots.audit.toolCall");
    case "approval_requested":
      return t("bots.audit.approvalRequested");
    case "approval_approve":
      return t("bots.audit.approved");
    case "approval_deny":
      return t("bots.audit.denied");
    case "approval_always_allow":
      return t("bots.audit.alwaysAllowed");
    case "message_sent":
      return t("bots.audit.messageSent");
    default:
      return t("bots.audit.other");
  }
}

// i18n: not translatable (platforms the host takes).
export const PLATFORMS = ["telegram", "discord", "slack", "email", "whatsapp", "signal"] as const;
export type Platform = (typeof PLATFORMS)[number];

export function platformLabel(platform: string): string {
  switch (platform) {
    case "email":
      return t("bots.gateways.mail.name");
    case "telegram":
      return "Telegram"; // i18n: not translatable (product name)
    case "discord":
      return "Discord"; // i18n: not translatable (product name)
    case "slack":
      return "Slack"; // i18n: not translatable (product name)
    case "whatsapp":
      return "WhatsApp"; // i18n: not translatable (product name)
    case "signal":
      return "Signal"; // i18n: not translatable (product name)
    default:
      return platform;
  }
}
