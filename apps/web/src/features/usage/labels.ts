import { t } from "@/i18n";
import type { BudgetPeriod, UsagePeriodKind, UsageProviderKind } from "@/protocol";

export type Tone = "fine" | "watch" | "near";

/** Amber from seventy percent, red from ninety. */
export const tone = (percent: number): Tone =>
  percent >= 90 ? "near" : percent >= 70 ? "watch" : "fine";

export const toneText: Record<Tone, string> = {
  fine: "text-done",
  watch: "text-decide",
  near: "text-fault",
};
export const toneBar: Record<Tone, string> = {
  fine: "bg-done",
  watch: "bg-decide",
  near: "bg-fault",
};
export const toneLabel = (x: Tone) =>
  x === "near"
    ? t("usage.page.tone.near")
    : x === "watch"
      ? t("usage.page.tone.watch")
      : t("usage.page.tone.fine");

export function meterName(label: string): string {
  if (label === "key_limit") return t("usage.meter.keyLimit");
  if (label === "token_pass") return t("usage.meter.tokenPass");
  return label;
}

const BALANCE: Record<string, () => string> = {
  spent: () => t("usage.balance.spent"),
  spent_today: () => t("usage.balance.spentToday"),
  spent_this_week: () => t("usage.balance.spentThisWeek"),
  spent_this_month: () => t("usage.balance.spentThisMonth"),
  remaining: () => t("usage.balance.remaining"),
  balance: () => t("usage.balance.balance"),
  granted: () => t("usage.balance.granted"),
  topped_up: () => t("usage.balance.toppedUp"),
  cash: () => t("usage.balance.cash"),
  voucher: () => t("usage.balance.voucher"),
};
export const balanceName = (label: string) => BALANCE[label]?.() ?? label;

export function kindName(kind: UsageProviderKind): string {
  switch (kind) {
    case "api_key":
      return t("usage.kind.apiKey");
    case "credits":
      return t("usage.kind.credits");
    case "subscription":
      return t("usage.kind.subscription");
  }
}

export function periodName(kind: UsagePeriodKind): string {
  switch (kind) {
    case "today":
      return t("usage.history.period.today");
    case "yesterday":
      return t("usage.history.period.yesterday");
    case "week":
      return t("usage.history.period.week");
    case "month":
      return t("usage.history.period.month");
  }
}

export function budgetPeriodName(period: BudgetPeriod): string {
  switch (period) {
    case "day":
      return t("usage.budget.day");
    case "week":
      return t("usage.budget.week");
    case "month":
      return t("usage.budget.month");
  }
}

/** The account's heading: the provider, with the account's own name when it has one. */
export const accountTitle = (provider: string, account: string) =>
  account === "default" ? provider : t("usage.account.named", { provider, account });
