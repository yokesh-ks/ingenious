import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { money, percent, relative, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { BudgetAction, BudgetCaps, BudgetLine, BudgetStatus } from "@/protocol";
import { useBudget } from "./api";
import { budgetPeriodName, toneBar, toneText } from "./labels";

const USD = "USD";

/** How much of a cap is spent, from 0 to 1 (more when over). */
export const share = (line: BudgetLine) =>
  line.cap > 0 ? line.spent / line.cap : line.spent > 0 ? 1 : 0;

/** A cap field's text: blank is no cap; otherwise an amount of zero or more. */
export function amount(text: string): number | null | "bad" {
  const trimmed = text.trim();
  if (!trimmed) return null;
  const value = Number(trimmed);
  return Number.isFinite(value) && value >= 0 ? value : "bad";
}

const levelTone = (line: BudgetLine) =>
  line.level === "reached" ? "near" : line.level === "near" ? "watch" : "fine";

function CapField({
  id,
  label,
  value,
  set,
}: {
  id: string;
  label: string;
  value: string;
  set: (v: string) => void;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        inputMode="decimal"
        placeholder={t("settings.usage.noCap")}
        value={value}
        onChange={(e) => set(e.target.value)}
        className="w-36"
      />
    </div>
  );
}

const show = (v: number | null) => (v === null ? "" : String(v));

/** Daily, weekly and monthly caps on what agents spend, and what happens at a cap. */
export function CapsForm({ caps, onSaved }: { caps: BudgetCaps; onSaved?: () => void }) {
  const { save } = useBudget();
  const [daily, setDaily] = useState(show(caps.daily));
  const [weekly, setWeekly] = useState(show(caps.weekly));
  const [monthly, setMonthly] = useState(show(caps.monthly));
  const [warn, setWarn] = useState(String(caps.warn_percent));
  const [atCap, setAtCap] = useState<BudgetAction>(caps.at_cap);
  const [problem, setProblem] = useState<string | null>(null);
  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    const values = [amount(daily), amount(weekly), amount(monthly)];
    if (values.includes("bad")) return setProblem(t("settings.usage.badAmount"));
    const warnAt = Number(warn);
    if (!Number.isInteger(warnAt) || warnAt < 1 || warnAt > 99)
      return setProblem(t("settings.usage.badPercent"));
    setProblem(null);
    const [d, w, m] = values as Array<number | null>;
    save.mutate(
      {
        daily: d ?? null,
        weekly: w ?? null,
        monthly: m ?? null,
        warn_percent: warnAt,
        at_cap: atCap,
      },
      { onSuccess: () => onSaved?.() },
    );
  };
  return (
    <form
      aria-label={t("settings.usage.capsTitle")}
      onSubmit={submit}
      className="flex flex-col gap-4"
    >
      <div className="flex flex-wrap gap-3">
        <CapField id="cap-daily" label={t("settings.usage.daily")} value={daily} set={setDaily} />
        <CapField
          id="cap-weekly"
          label={t("settings.usage.weekly")}
          value={weekly}
          set={setWeekly}
        />
        <CapField
          id="cap-monthly"
          label={t("settings.usage.monthly")}
          value={monthly}
          set={setMonthly}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="cap-warn">{t("settings.usage.warnAt")}</Label>
        <Input
          id="cap-warn"
          inputMode="numeric"
          value={warn}
          onChange={(e) => setWarn(e.target.value)}
          className="w-24"
        />
        <span className="text-xs text-ink-faint">{t("settings.usage.warnHint")}</span>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">{t("settings.usage.atCap")}</legend>
        <RadioGroup value={atCap} onValueChange={(v) => setAtCap(v as BudgetAction)}>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="cap-pause" value="pause" />
            <Label htmlFor="cap-pause" className="font-normal">
              {t("settings.usage.pause")}
            </Label>
          </div>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="cap-free" value="free_models_only" />
            <Label htmlFor="cap-free" className="font-normal">
              {t("settings.usage.freeOnly")}
            </Label>
          </div>
        </RadioGroup>
      </fieldset>
      {problem && (
        <p role="alert" className="text-sm text-fault">
          {problem}
        </p>
      )}
      {save.error && (
        <p role="alert" className="text-sm text-fault">
          {save.error.message}
        </p>
      )}
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {t("settings.usage.save")}
        </Button>
        {save.isSuccess && (
          <span role="status" className="text-sm text-done">
            {t("settings.usage.saved")}
          </span>
        )}
      </div>
    </form>
  );
}

/** Spend against each cap, with a way to change the caps. */
export function Budget({ status }: { status: BudgetStatus }) {
  const [editing, setEditing] = useState(false);
  const reached = status.lines.find((l) => l.period === status.reached);
  return (
    <section aria-label={t("usage.budget.title")} className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <h2 className="flex-1 font-medium">{t("usage.budget.title")}</h2>
        <Button size="sm" variant="outline" onClick={() => setEditing(true)}>
          {t("usage.budget.change")}
        </Button>
      </div>
      {reached && (
        <p role="alert" className="rounded-md bg-fault-wash px-3 py-2 text-sm text-fault">
          {status.caps.at_cap === "pause"
            ? t("usage.budget.paused", { when: relative(reached.until) })
            : t("usage.budget.freeOnly", { when: relative(reached.until) })}
        </p>
      )}
      {status.lines.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.usage.capsAbout")}</p>
      ) : (
        <div className="grid gap-3 sm:grid-cols-3">
          {status.lines.map((line) => {
            const level = levelTone(line);
            return (
              <div
                key={line.period}
                className="flex flex-col gap-1.5 rounded-lg border border-line p-3"
              >
                <span className="text-xs text-ink-muted">{budgetPeriodName(line.period)}</span>
                <span className={cn("text-lg font-medium tabular-nums", toneText[level])}>
                  {t("usage.budget.spentOf", {
                    spent: money(line.spent, USD),
                    cap: money(line.cap, USD),
                  })}
                </span>
                <div className="h-1.5 overflow-hidden rounded-full bg-surface-sunken">
                  <div
                    className={cn("h-full rounded-full", toneBar[level])}
                    style={{ width: `${Math.min(100, share(line) * 100)}%` }}
                  />
                </div>
                <span className="text-xs text-ink-faint">
                  {t("usage.budget.resets", {
                    share: percent(share(line)),
                    when: relative(line.until),
                  })}
                </span>
              </div>
            );
          })}
        </div>
      )}
      <p className="text-xs text-ink-faint">{t("usage.budget.estimate")}</p>
      <Dialog open={editing} onOpenChange={setEditing}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("settings.usage.capsTitle")}</DialogTitle>
            <DialogDescription>{t("settings.usage.capsAbout")}</DialogDescription>
          </DialogHeader>
          <CapsForm caps={status.caps} onSaved={() => setEditing(false)} />
        </DialogContent>
      </Dialog>
    </section>
  );
}
