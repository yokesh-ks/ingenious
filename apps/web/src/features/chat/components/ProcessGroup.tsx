import { BrainIcon, ChevronDownIcon, ChevronUpIcon, FileInputIcon } from "lucide-react";
import { useId, useState } from "react";
import { Trace } from "@/components/ai-elements/trace";
import { cn } from "@/lib/utils";
import type { ChatGroup } from "../model/build-chat";
import ChatRow, { type RowHandlers } from "./ChatRow";
import { CATEGORY_ICONS } from "./category-icons";

/**
 * A run of reasoning and tool calls under one title. Inside a turn
 * (`live`) the rows show directly, with no header or height cap: a running
 * turn streams them, and a finished one carries the title on its control
 * line. A group outside any turn, in sessions logged before turns, starts
 * closed under its own header; one still waiting for the user is open.
 */
export default function ProcessGroup({
  group,
  live = false,
  ...handlers
}: { group: ChatGroup; live?: boolean } & RowHandlers) {
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? (group.running || group.waiting);
  const bodyId = useId();
  // With no tool calls, the reasoning (or context) icon, as its rows use.
  const Icon = group.activity
    ? CATEGORY_ICONS[group.activity]
    : group.items.every((i) => i.role === "context")
      ? FileInputIcon
      : BrainIcon;
  const Chevron = open ? ChevronUpIcon : ChevronDownIcon;

  if (live) {
    return (
      <Trace>
        {group.items.map((item) => (
          <ChatRow key={item.id} item={item} {...handlers} />
        ))}
      </Trace>
    );
  }
  return (
    <section className="flex flex-col gap-2">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={bodyId}
        data-activity={group.activity ?? "analysis"}
        onClick={() => setToggled(!open)}
        className="group/header flex w-fit items-center gap-1.5 rounded text-sm text-muted-foreground/80 outline-none hover:text-muted-foreground focus-visible:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
      >
        <span className="relative flex size-3.5 items-center justify-center">
          <Icon
            aria-hidden
            className={cn(
              "size-3.5",
              open ? "hidden" : "group-hover/header:hidden group-focus-visible/header:hidden",
            )}
          />
          <Chevron
            aria-hidden
            className={cn(
              "size-3.5",
              open ? "block" : "hidden group-hover/header:block group-focus-visible/header:block",
            )}
          />
        </span>
        {group.title}
      </button>
      {open && (
        <Trace
          id={bodyId}
          className="max-h-[min(400px,50vh)] overflow-y-auto pl-0.5 [mask-image:linear-gradient(to_bottom,transparent,black_24px,black_calc(100%-24px),transparent)] py-6 -my-6"
        >
          {group.items.map((item) => (
            <ChatRow key={item.id} item={item} {...handlers} />
          ))}
        </Trace>
      )}
    </section>
  );
}
