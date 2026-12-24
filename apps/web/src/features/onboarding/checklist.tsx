import { Link } from "@tanstack/react-router";
import { CheckCircle2, Circle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { type MessageKey, number, t } from "@/i18n";
import { useChecklist } from "./api";

const ITEMS: Array<{
  key: "provider" | "project" | "chat" | "session";
  label: MessageKey;
  to: string;
}> = [
  { key: "provider", label: "onboarding.checklist.provider", to: "/settings/providers" },
  { key: "project", label: "onboarding.checklist.project", to: "/chat" },
  { key: "chat", label: "onboarding.checklist.chat", to: "/chat" },
  { key: "session", label: "onboarding.checklist.session", to: "/chat" },
];

/** Getting started: four first steps, read from the host every few seconds. */
export function Checklist({ onDismiss }: { onDismiss: () => void }) {
  const checklist = useChecklist();
  if (!checklist.data) return null;
  const done = ITEMS.filter((i) => checklist.data[i.key]).length;
  if (done === ITEMS.length) return null;
  return (
    <aside
      className="rounded-lg border border-line bg-surface p-4"
      aria-labelledby="checklist-title"
    >
      <div className="flex items-center gap-3">
        <h2 id="checklist-title" className="flex-1 font-medium">
          {t("onboarding.checklist.title")}
        </h2>
        <span className="text-sm text-ink-muted">
          {t("onboarding.checklist.progress", { done: number(done), total: number(ITEMS.length) })}
        </span>
        <Button variant="ghost" size="sm" onClick={onDismiss}>
          {t("onboarding.checklist.dismiss")}
        </Button>
      </div>
      <Progress value={(done / ITEMS.length) * 100} className="my-3" aria-hidden="true" />
      <ul className="grid gap-1 sm:grid-cols-2">
        {ITEMS.map((item) => {
          const finished = checklist.data[item.key];
          return (
            <li key={item.key} className="flex items-center gap-2 text-sm">
              {finished ? (
                <CheckCircle2 className="size-4 text-done" aria-hidden="true" />
              ) : (
                <Circle className="size-4 text-ink-faint" aria-hidden="true" />
              )}
              {finished ? (
                <span className="text-ink-muted line-through">{t(item.label)}</span>
              ) : (
                <Link to={item.to} className="hover:underline">
                  {t(item.label)}
                </Link>
              )}
            </li>
          );
        })}
      </ul>
    </aside>
  );
}
