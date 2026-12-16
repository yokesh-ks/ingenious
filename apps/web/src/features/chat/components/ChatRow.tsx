import {
  AppWindowIcon,
  BrainIcon,
  ChevronDownIcon,
  ChevronUpIcon,
  FileInputIcon,
} from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import type { ApprovalDecision, QuestionAnswer, SkillSource } from "@/api/types";
import Markdown from "@/components/markdown/Markdown";
import { t } from "@/i18n";
import { useOpenFile } from "@/lib/open-file";
import { useOpenPreview } from "@/lib/open-preview";
import { cn } from "@/lib/utils";
import type { ProcessItem } from "../model/build-chat";
import { category, rowDetail, toolDisplayName } from "../model/build-chat";
import { PREVIEW_OPEN, previewDetail, previewTarget } from "../model/preview-open";
import { CATEGORY_ICONS } from "./category-icons";
import ToolBody from "./ToolBody";

export interface RowHandlers {
  /** Opens a file a row links to. */
  onOpenFile?: (path: string) => void;
  onAnswerApproval?: (callId: string, decision: ApprovalDecision, folder?: SkillSource) => void;
  onAnswerQuestion?: (callId: string, answers: QuestionAnswer[]) => void;
}

/** The first non-empty line of a reasoning block. */
function firstLine(text: string): string {
  return (
    text
      .split("\n")
      .map((line) => line.trim())
      .find((line) => line !== "") ?? ""
  );
}

/**
 * One reasoning block or tool call in a process group: `[icon] Name ·
 * detail` on one line, opening to its full body. A row whose card waits
 * for the user starts open.
 */
export default function ChatRow({
  item,
  onOpenFile,
  onAnswerApproval,
  onAnswerQuestion,
}: { item: ProcessItem } & RowHandlers) {
  const waiting =
    item.role === "tool" &&
    (item.approval?.status === "pending" || item.question?.status === "pending");
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? waiting;
  const openFile = useOpenFile();
  const openPreview = useOpenPreview();
  const openFromPanel = (path: string) => openFile?.({ path });
  const toggle = () => setToggled(!open);
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    // Keys pressed on the file link inside belong to the link.
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      toggle();
    }
  };

  const isTool = item.role === "tool";
  const Icon = isTool
    ? CATEGORY_ICONS[category(item.name)]
    : item.role === "context"
      ? FileInputIcon
      : BrainIcon;
  const name = isTool
    ? (item.helper?.name ?? toolDisplayName(item.name))
    : item.role === "context"
      ? t("chat.chatRow.contextInjection")
      : t("chat.chatRow.think");
  const isPreview = isTool && item.name === PREVIEW_OPEN;
  const detail = isPreview
    ? { text: previewDetail(item.args), path: null }
    : isTool
      ? rowDetail(item.args)
      : item.role === "context"
        ? { text: item.summary, path: null }
        : { text: firstLine(item.text), path: null };
  const failed = isTool && item.status === "error";
  // An opened preview links to its tab (PRD §6.2 Workspace panel).
  const preview =
    isPreview && item.status === "done" && openPreview ? previewTarget(item.meta) : null;
  const Chevron = open ? ChevronUpIcon : ChevronDownIcon;

  return (
    <div
      data-variant={isTool ? item.name : item.role}
      data-state={failed ? "error" : "ok"}
      data-chat-call={isTool ? item.callId : undefined}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: the row holds a file link, and a button cannot contain one */}
      <div
        role="button"
        tabIndex={0}
        aria-label={detail.text ? `${name} · ${detail.text}` : name}
        aria-expanded={open}
        onClick={toggle}
        onKeyDown={onKeyDown}
        className="group/row flex min-w-0 cursor-pointer items-center gap-1.5 rounded text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
      >
        <span className="relative flex size-3.5 shrink-0 items-center justify-center">
          <Icon
            aria-hidden
            className={cn(
              "size-3.5",
              open ? "hidden" : "group-hover/row:hidden group-focus-visible/row:hidden",
            )}
          />
          <Chevron
            aria-hidden
            className={cn(
              "size-3.5",
              open ? "block" : "hidden group-hover/row:block group-focus-visible/row:block",
            )}
          />
        </span>
        <span className="shrink-0 font-medium">{name}</span>
        {detail.text && (
          <span className="min-w-0 truncate">
            {"· "}
            {detail.path && !failed ? (
              <button
                type="button"
                className="underline decoration-dotted underline-offset-2 hover:text-foreground"
                onClick={(e) => {
                  e.stopPropagation();
                  if (detail.path) (onOpenFile ?? openFromPanel)(detail.path);
                }}
              >
                {detail.text}
              </button>
            ) : (
              detail.text
            )}
          </span>
        )}
        {preview && (
          <button
            type="button"
            className="inline-flex shrink-0 items-center gap-1 rounded px-1 text-xs font-medium text-foreground underline-offset-2 hover:underline focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
            onClick={(e) => {
              e.stopPropagation();
              openPreview?.(preview.port, preview.page);
            }}
          >
            <AppWindowIcon aria-hidden className="size-3.5" />
            {t("chat.chatRow.openPreview")}
          </button>
        )}
      </div>
      {open && (
        <div className="mt-1 ml-5">
          {isTool ? (
            <ToolBody
              tool={item}
              onAnswerApproval={onAnswerApproval}
              onAnswerQuestion={onAnswerQuestion}
            />
          ) : item.role === "context" ? (
            <pre className="max-h-56 overflow-auto rounded-2xl bg-muted/50 px-4 py-3 font-mono text-[11px] leading-4 whitespace-pre-wrap">
              {item.text}
            </pre>
          ) : (
            <div className="text-[13px] leading-5 text-muted-foreground">
              <Markdown text={item.text} />
            </div>
          )}
        </div>
      )}
    </div>
  );
}
