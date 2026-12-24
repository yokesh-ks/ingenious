import { MessageCircleQuestion } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { t } from "@/i18n";
import type { QuestionAnswer } from "@/protocol";
import type { QuestionCard } from "../reducer";

/** The questions the agent asked: pick an option per question, or type another answer. */
export function QuestionPanel({
  card,
  callId,
  onSubmit,
}: {
  card: QuestionCard;
  callId: string;
  onSubmit?: (answers: QuestionAnswer[]) => void;
}) {
  const [selected, setSelected] = useState<Record<string, string[]>>({});
  const [custom, setCustom] = useState<Record<string, string>>({});
  const answerable = card.status === "pending" && onSubmit;
  const answers = (): QuestionAnswer[] =>
    card.questions.map((q) => {
      const other = custom[q.id]?.trim();
      return { id: q.id, selected: selected[q.id] ?? [], ...(other ? { custom: other } : {}) };
    });
  const complete = card.questions.every(
    (q) => (selected[q.id]?.length ?? 0) > 0 || Boolean(custom[q.id]?.trim()),
  );
  return (
    <section
      aria-label={
        card.status === "pending"
          ? t("chat.questionPanel.questions")
          : t("chat.questionPanel.questionsAndAnswers")
      }
      className={
        card.status === "pending"
          ? "flex flex-col gap-3 rounded-lg border border-decide/40 bg-decide-wash p-3"
          : "flex flex-col gap-3 rounded-lg border border-line bg-surface p-3"
      }
    >
      {card.status === "pending" && (
        <p className="flex items-center gap-2 text-sm font-medium">
          <MessageCircleQuestion aria-hidden className="size-4 text-decide" />
          {t("chat.questionPanel.waitingForYourAnswer")}
        </p>
      )}
      {card.questions.map((q) => {
        const answered = card.answers?.find((a) => a.id === q.id);
        const name = `${callId}-${q.id}`;
        return (
          <fieldset key={q.id} className="flex flex-col gap-2" disabled={!answerable}>
            <legend className="mb-1 text-sm font-medium">
              {q.header && <span className="mr-2 text-ink-muted">{q.header}</span>}
              {q.question}
            </legend>
            {answerable ? (
              q.multi_select ? (
                q.options.map((option) => {
                  const id = `${name}-${option.label}`;
                  const checked = selected[q.id]?.includes(option.label) ?? false;
                  return (
                    <div key={option.label} className="flex items-start gap-2">
                      <Checkbox
                        id={id}
                        checked={checked}
                        onCheckedChange={(on) =>
                          setSelected((s) => ({
                            ...s,
                            [q.id]: on
                              ? [...(s[q.id] ?? []), option.label]
                              : (s[q.id] ?? []).filter((l) => l !== option.label),
                          }))
                        }
                      />
                      <OptionLabel
                        htmlFor={id}
                        label={option.label}
                        description={option.description}
                      />
                    </div>
                  );
                })
              ) : (
                <RadioGroup
                  value={selected[q.id]?.[0] ?? ""}
                  onValueChange={(value) => setSelected((s) => ({ ...s, [q.id]: [value] }))}
                >
                  {q.options.map((option) => {
                    const id = `${name}-${option.label}`;
                    return (
                      <div key={option.label} className="flex items-start gap-2">
                        <RadioGroupItem id={id} value={option.label} />
                        <OptionLabel
                          htmlFor={id}
                          label={option.label}
                          description={option.description}
                        />
                      </div>
                    );
                  })}
                </RadioGroup>
              )
            ) : (
              <p className="text-sm">
                {answered
                  ? [...answered.selected, ...(answered.custom ? [answered.custom] : [])].join(", ")
                  : t("chat.questionPanel.skipped")}
              </p>
            )}
            {answerable && (
              <Input
                aria-label={t("chat.questionPanel.otherAnswer")}
                placeholder={t("chat.questionPanel.otherAnswer")}
                value={custom[q.id] ?? ""}
                onChange={(e) => setCustom((c) => ({ ...c, [q.id]: e.target.value }))}
                className="max-w-sm"
              />
            )}
          </fieldset>
        );
      })}
      {card.status === "cancelled" && (
        <p className="text-sm text-ink-muted">
          {t("chat.questionPanel.thisQuestionSetWasCancelled")}
        </p>
      )}
      {answerable && (
        <div className="flex gap-2">
          <Button size="sm" disabled={!complete} onClick={() => onSubmit(answers())}>
            {t("chat.questionPanel.submitAnswers")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onSubmit(card.questions.map((q) => ({ id: q.id, selected: [] })))}
          >
            {t("chat.questionPanel.skip")}
          </Button>
        </div>
      )}
    </section>
  );
}

function OptionLabel({
  htmlFor,
  label,
  description,
}: {
  htmlFor: string;
  label: string;
  description: string | null;
}) {
  return (
    <Label htmlFor={htmlFor} className="flex flex-col items-start gap-0.5 font-normal">
      <span>{label}</span>
      {description && <span className="text-xs text-ink-muted">{description}</span>}
    </Label>
  );
}
