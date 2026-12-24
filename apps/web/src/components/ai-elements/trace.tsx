import { ChevronDownIcon, ChevronUpIcon, type LucideIcon } from "lucide-react";
import type { HTMLAttributes, KeyboardEvent, ReactNode } from "react";
import { cn } from "@/lib/utils";

/**
 * Trace: the one shape every agent step renders through (PRD 2.0 §19.1).
 * Reasoning, tool, plan, task and subagent steps share the same states, so a
 * transcript, a session card or a bot's log can show any of them alike.
 */

export const stepStates = [
  "pending",
  "running",
  "complete",
  "error",
  "input-available",
  "output-available",
  "output-error",
] as const;

/**
 * Where a step stands. `input-available` means the step waits on the user's
 * input (an approval or a question); `output-available` and `output-error`
 * are a finished tool call's result.
 */
export type StepState = (typeof stepStates)[number];

export type StepKind = "reasoning" | "tool" | "plan" | "task" | "subagent" | "context";

/** One agent step, as any surface describes it. */
export interface Step {
  id: string;
  kind: StepKind;
  state: StepState;
  title: string;
  detail?: string;
}

/** True once a step has settled, well or badly. */
export function isStepSettled(state: StepState): boolean {
  return (
    state === "complete" ||
    state === "error" ||
    state === "output-available" ||
    state === "output-error"
  );
}

/** True when a step failed. */
export function isStepFailed(state: StepState): boolean {
  return state === "error" || state === "output-error";
}

/** A tool call's state, from its run status and any card that waits on the user. */
export function toolStepState(tool: {
  status: "running" | "done" | "error";
  waiting?: boolean;
}): StepState {
  if (tool.waiting) return "input-available";
  if (tool.status === "running") return "running";
  return tool.status === "error" ? "output-error" : "output-available";
}

/** A column of steps. */
export function Trace({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div data-slot="trace" className={cn("flex flex-col gap-1", className)} {...props} />;
}

export interface TraceStepProps extends Omit<HTMLAttributes<HTMLDivElement>, "title"> {
  kind: StepKind;
  state: StepState;
  icon: LucideIcon;
  /** The one-line header; the row's accessible name is `label`. */
  header: ReactNode;
  label: string;
  open: boolean;
  onToggle: () => void;
  /** The body shown while open. */
  children?: ReactNode;
}

/**
 * One step: `[icon] header` on one line, opening to its body. The icon turns
 * into a chevron on hover and while open.
 */
export function TraceStep({
  kind,
  state,
  icon: Icon,
  header,
  label,
  open,
  onToggle,
  children,
  className,
  ...props
}: TraceStepProps) {
  const Chevron = open ? ChevronUpIcon : ChevronDownIcon;
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    // Keys pressed on a link or button inside belong to it.
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onToggle();
    }
  };
  return (
    <div
      data-slot="trace-step"
      data-kind={kind}
      data-step-state={state}
      className={className}
      {...props}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: the header can hold a link, and a button cannot contain one */}
      <div
        role="button"
        tabIndex={0}
        aria-label={label}
        aria-expanded={open}
        onClick={onToggle}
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
        {header}
      </div>
      {open && children && <div className="mt-1 ml-5">{children}</div>}
    </div>
  );
}

type KindStepProps = Omit<TraceStepProps, "kind">;

export const Reasoning = (props: KindStepProps) => <TraceStep kind="reasoning" {...props} />;
export const Tool = (props: KindStepProps) => <TraceStep kind="tool" {...props} />;
export const Plan = (props: KindStepProps) => <TraceStep kind="plan" {...props} />;
export const Task = (props: KindStepProps) => <TraceStep kind="task" {...props} />;
export const Subagent = (props: KindStepProps) => <TraceStep kind="subagent" {...props} />;
