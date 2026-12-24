import { Bell, Check, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { number, relative, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { InboxEvent } from "@/protocol";
import { badge, canAnswer, FILTERS, type Filter, filterEvents, kindLabel, useInbox } from "./inbox";

const filterLabel: Record<Filter, () => string> = {
  all: () => t("inbox.inboxBell.filterAll"),
  attention: () => t("inbox.inboxBell.filterAttention"),
  runs: () => t("inbox.inboxBell.filterRuns"),
  reviews: () => t("inbox.inboxBell.filterReviews"),
  other: () => t("inbox.inboxBell.filterOther"),
};

function EventRow({
  event,
  onOpen,
  onRead,
  onAnswer,
}: {
  event: InboxEvent;
  onOpen: () => void;
  onRead: () => void;
  onAnswer: (decision: "approve" | "deny") => void;
}) {
  return (
    <li
      className={cn(
        "flex flex-col gap-1.5 border-b border-line px-3 py-2.5",
        !event.read && "bg-cobalt-wash/40",
      )}
    >
      <button type="button" onClick={onOpen} className="flex items-start gap-2 text-left">
        <span
          aria-label={event.read ? undefined : t("inbox.inboxBell.unread")}
          className={cn(
            "mt-1.5 size-1.5 shrink-0 rounded-full",
            event.read ? "bg-transparent" : "bg-cobalt",
          )}
        />
        <span className="flex min-w-0 flex-1 flex-col">
          <span
            className={cn("text-xs", event.kind === "run_failed" ? "text-fault" : "text-ink-muted")}
          >
            {kindLabel(event.kind)} · {relative(event.created_at)}
          </span>
          <span className="text-sm">{event.title}</span>
        </span>
      </button>
      {(canAnswer(event) || !event.read) && (
        <div className="flex gap-1.5 pl-3.5">
          {canAnswer(event) && (
            <>
              <Button size="xs" onClick={() => onAnswer("approve")} className="gap-1">
                <Check aria-hidden />
                {t("inbox.inboxBell.approve")}
              </Button>
              <Button
                size="xs"
                variant="outline"
                onClick={() => onAnswer("deny")}
                className="gap-1"
              >
                <X aria-hidden />
                {t("inbox.inboxBell.deny")}
              </Button>
            </>
          )}
          {!event.read && (
            <Button size="xs" variant="ghost" onClick={onRead}>
              {t("inbox.inboxBell.markRead")}
            </Button>
          )}
        </div>
      )}
    </li>
  );
}

/** The bell in the top bar and the Activity Inbox it opens. */
export function InboxBell() {
  const inbox = useInbox();
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [unreadOnly, setUnreadOnly] = useState(false);
  const shown = filterEvents(inbox.events, filter, unreadOnly);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          size="icon-sm"
          className="relative"
          aria-label={
            inbox.unread > 0
              ? t("inbox.inboxBell.openUnread", { count: number(inbox.unread) })
              : t("inbox.inboxBell.open")
          }
        >
          <Bell />
          {inbox.unread > 0 && (
            <span
              aria-hidden
              className="absolute -top-0.5 -right-0.5 min-w-4 rounded-full bg-cobalt px-1 text-[10px] leading-4 font-medium text-white tabular-nums"
            >
              {badge(inbox.unread)}
            </span>
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-96 p-0" aria-label={t("inbox.inboxBell.title")}>
        <div className="flex items-center justify-between border-b border-line px-3 py-2">
          <h2 className="font-medium">{t("inbox.inboxBell.title")}</h2>
          <Button
            size="xs"
            variant="ghost"
            disabled={inbox.unread === 0}
            onClick={() => void inbox.markAllRead()}
          >
            {t("inbox.inboxBell.markAllRead")}
          </Button>
        </div>
        <div className="flex flex-col gap-2 border-b border-line px-3 py-2">
          <ToggleGroup
            type="single"
            size="sm"
            variant="outline"
            aria-label={t("inbox.inboxBell.filterByKind")}
            value={filter}
            onValueChange={(next) => next && setFilter(next as Filter)}
            className="flex-wrap"
          >
            {FILTERS.map((name) => (
              <ToggleGroupItem key={name} value={name} className="px-2 text-xs">
                {filterLabel[name]()}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <div className="flex items-center gap-2">
            <Switch id="inbox-unread" checked={unreadOnly} onCheckedChange={setUnreadOnly} />
            <Label htmlFor="inbox-unread" className="text-xs">
              {t("inbox.inboxBell.unreadOnly")}
            </Label>
          </div>
        </div>
        {inbox.loading ? (
          <div role="status" className="grid place-items-center py-8">
            <Spinner />
          </div>
        ) : shown.length === 0 ? (
          <p className="py-8 text-center text-sm text-ink-muted">{t("inbox.inboxBell.empty")}</p>
        ) : (
          <ScrollArea className="max-h-[28rem]">
            <ul aria-label={t("inbox.inboxBell.title")}>
              {shown.map((event) => (
                <EventRow
                  key={event.id}
                  event={event}
                  onOpen={() => {
                    setOpen(false);
                    inbox.open(event);
                  }}
                  onRead={() => void inbox.markRead(event.id)}
                  onAnswer={(decision) => inbox.answer(event, decision)}
                />
              ))}
            </ul>
          </ScrollArea>
        )}
      </PopoverContent>
    </Popover>
  );
}
