import { FileText, Image as ImageIcon } from "lucide-react";
import { useState } from "react";
import { Bubble, BubbleContent } from "@/components/ai-elements/bubble";
import { Message, MessageContent } from "@/components/ai-elements/message";
import { Markdown } from "@/components/markdown/markdown";
import { type StepState, TraceStep } from "@/components/ai-elements/trace";
import { number, t } from "@/i18n";
import type { ApprovalDecision, QuestionAnswer, SkillSource } from "@/protocol";
import type { Notice, SessionItem, ToolItem } from "../reducer";
import { MessageActions } from "../branches";
import { CheckpointActions } from "../checkpoints";
import { ApprovalPanel } from "./approval-panel";
import { useTranscript } from "./context";
import { QuestionPanel } from "./question-panel";
import { ToolBody } from "./tool-body";
import { firstLine, ReasoningIcon, TOOL_ICONS, toolDetail, toolKind, toolName } from "./tools";

export type Answers = {
  onApproval?: (callId: string, decision: ApprovalDecision, folder?: SkillSource) => void;
  onQuestion?: (callId: string, answers: QuestionAnswer[]) => void;
};

/** One timeline item, as the transcript shows it. */
export function ItemRow({ item, answers }: { item: SessionItem; answers: Answers }) {
  switch (item.kind) {
    case "message":
      return item.role === "user" ? (
        <Message align="end">
          <MessageContent>
            <Bubble>
              <BubbleContent className={item.steering ? "italic" : undefined}>
                {item.text && <p className="whitespace-pre-wrap">{item.text}</p>}
                {item.images.length > 0 && (
                  <ul className="mt-1.5 flex flex-wrap gap-1" aria-label={t("web.session.images")}>
                    {item.images.map((image) => (
                      <li
                        key={image.name}
                        className="inline-flex items-center gap-1 rounded bg-surface-sunken px-1.5 py-0.5 text-xs not-italic"
                      >
                        <ImageIcon aria-hidden className="size-3" />
                        {image.name}
                      </li>
                    ))}
                  </ul>
                )}
              </BubbleContent>
            </Bubble>
            {!item.steering && <MessageActions itemId={item.id} text={item.text} />}
          </MessageContent>
        </Message>
      ) : (
        <Message>
          <MessageContent>
            <Markdown text={item.text} />
          </MessageContent>
        </Message>
      );
    case "reasoning":
      return (
        <Collapsing
          kind="reasoning"
          icon={ReasoningIcon}
          name={t("chat.chatRow.think")}
          detail={firstLine(item.text)}
          state="complete"
        >
          <div className="text-ink-muted [&_.markdown]:text-sm">
            <Markdown text={item.text} />
          </div>
        </Collapsing>
      );
    case "context":
      return (
        <Collapsing
          kind="context"
          icon={FileText}
          name={t("chat.chatRow.contextInjection")}
          detail={
            item.context.type === "compaction"
              ? t("session.reducer.compactionSummary")
              : [
                  ...item.context.files,
                  ...(item.context.skills ? [t("web.session.skills")] : []),
                ].join(", ") || t("session.reducer.systemPrompt")
          }
          state="complete"
        >
          <pre className="max-h-72 overflow-auto font-mono text-xs whitespace-pre-wrap text-ink-muted">
            {item.text}
          </pre>
        </Collapsing>
      );
    case "tool":
      return <ToolRow tool={item} answers={answers} />;
    case "notice":
      return <NoticeRow notice={item.notice} />;
  }
}

function NoticeRow({ notice }: { notice: Notice }) {
  const info = useTranscript();
  return (
    <div className="flex flex-col items-center gap-1 py-1">
      <p role="note" className="text-center text-xs text-ink-muted">
        {noticeText(notice)}
      </p>
      {notice.type === "checkpoint" && info && !info.readOnly && (
        <CheckpointActions sessionId={info.sessionId} checkpoint={notice.number} />
      )}
    </div>
  );
}

function waitingOnYou(tool: ToolItem): boolean {
  return (
    (tool.approval !== null && tool.approval.decision === null) ||
    tool.question?.status === "pending"
  );
}

function stepState(tool: ToolItem): StepState {
  if (waitingOnYou(tool)) return "input-available";
  if (tool.status === "running") return "running";
  return tool.status === "done" ? "output-available" : "output-error";
}

function ToolRow({ tool, answers }: { tool: ToolItem; answers: Answers }) {
  const waiting = waitingOnYou(tool);
  const { detail } = toolDetail(tool.args);
  const name = tool.helper?.name ?? toolName(tool.name);
  return (
    <Collapsing
      kind={tool.helper ? "subagent" : tool.todos ? "plan" : "tool"}
      icon={TOOL_ICONS[toolKind(tool.name)]}
      name={name}
      detail={tool.status === "stopped" ? `${detail} · ${t("chat.turnControl.stopped")}` : detail}
      state={stepState(tool)}
      openWhile={waiting}
    >
      <div className="flex flex-col gap-2">
        {tool.question ? (
          <QuestionPanel
            card={tool.question}
            callId={tool.callId}
            onSubmit={answers.onQuestion && ((a) => answers.onQuestion?.(tool.callId, a))}
          />
        ) : (
          <>
            {tool.approval && (
              <ApprovalPanel
                approval={tool.approval}
                onAnswer={answers.onApproval && ((d, f) => answers.onApproval?.(tool.callId, d, f))}
              />
            )}
            {!waiting && <ToolBody tool={tool} />}
          </>
        )}
      </div>
    </Collapsing>
  );
}

/** A one-line step that opens to its body; it starts open while it waits on you. */
function Collapsing({
  kind,
  icon,
  name,
  detail,
  state,
  openWhile = false,
  children,
}: {
  kind: "reasoning" | "tool" | "plan" | "subagent" | "context";
  icon: typeof FileText;
  name: string;
  detail: string;
  state: StepState;
  openWhile?: boolean;
  children: React.ReactNode;
}) {
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? openWhile;
  const label = detail ? t("chat.turnControl.titledLabel", { title: name, label: detail }) : name;
  return (
    <TraceStep
      kind={kind}
      state={state}
      icon={icon}
      label={label}
      open={open}
      onToggle={() => setToggled(!open)}
      header={
        <>
          <span className="shrink-0 font-medium">{name}</span>
          {detail && <span className="min-w-0 truncate">{detail}</span>}
          {state === "running" && (
            <span className="ml-1 size-1.5 shrink-0 animate-pulse rounded-full bg-live" />
          )}
          {state === "input-available" && (
            <span className="ml-1 shrink-0 text-xs text-decide">
              {t("session.sessionIndicator.waiting")}
            </span>
          )}
          {state === "output-error" && (
            <span className="ml-1 size-1.5 shrink-0 rounded-full bg-fault" />
          )}
        </>
      }
    >
      {children}
    </TraceStep>
  );
}

export function noticeText(notice: Notice): string {
  switch (notice.type) {
    case "reverted":
      return t(
        notice.count === 1 ? "session.reducer.revertedOneFile" : "session.reducer.revertedFiles",
        {
          count: number(notice.count),
        },
      );
    case "compacted": {
      const what = notice.nearLimit
        ? t("session.reducer.compactedNearLimit")
        : t("session.reducer.compacted");
      return notice.saved
        ? t("session.reducer.compactedSaving", {
            what,
            before: number(notice.saved[0]),
            after: number(notice.saved[1]),
          })
        : what;
    }
    case "interrupted":
      return t("session.reducer.turnInterrupted");
    case "approval-mode":
      return t("session.reducer.approvalMode", {
        mode: t(
          notice.mode === "ask"
            ? "lib.approvalMode.ask"
            : notice.mode === "auto_edit"
              ? "lib.approvalMode.autoEdit"
              : "lib.approvalMode.fullAuto",
        ),
      });
    case "work-mode":
      return t(notice.mode === "plan" ? "session.reducer.planMode" : "session.reducer.buildMode");
    case "checkpoint":
      return t("session.reducer.checkpoint", {
        number: number(notice.number),
        label: notice.label,
      });
    case "checkpoint-restored":
      return t("session.reducer.checkpointRestored", {
        number: number(notice.number),
        saved: number(notice.saved),
      });
  }
}
