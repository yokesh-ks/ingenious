import { BellIcon } from "lucide-react";
import { useState } from "react";
import type { InboxEvent, InboxKind } from "@/api/types";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { type MessageKey, t } from "@/i18n";
import { navigate } from "@/lib/router";
import { useInbox } from "../hooks/use-inbox";
import { canAnswer, filterInbox, type InboxFilter, inboxFilters } from "../model/filter";

const KIND_LABELS: Record<InboxKind, MessageKey> = {
  approval_requested: "inbox.inboxBell.kindApproval",
  agent_question: "inbox.inboxBell.kindQuestion",
  run_finished: "inbox.inboxBell.kindRunFinished",
  run_failed: "inbox.inboxBell.kindRunFailed",
  review_completed: "inbox.inboxBell.kindReview",
  scan_completed: "inbox.inboxBell.kindScan",
  routine_delivered: "inbox.inboxBell.kindRoutine",
  usage_alert: "inbox.inboxBell.kindUsage",
  capture: "inbox.inboxBell.kindCapture",
};

const FILTER_LABELS: Record<InboxFilter, MessageKey> = {
  all: "inbox.inboxBell.filterAll",
  attention: "inbox.inboxBell.filterAttention",
  runs: "inbox.inboxBell.filterRuns",
  reviews: "inbox.inboxBell.filterReviews",
  other: "inbox.inboxBell.filterOther",
};

interface Props {
  createSocket?: (url: string) => WebSocket;
}

/** The top bar's bell and the Activity Inbox it opens (PRD 2.0 §8). */
export function InboxBell({ createSocket }: Props) {
  const { events, unread, error, markRead, markAllRead, answer } = useInbox({ createSocket });
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState<InboxFilter>("all");
  const [unreadOnly, setUnreadOnly] = useState(false);
  const shown = filterInbox(events, filter, unreadOnly);

  const openEvent = (event: InboxEvent) => {
    if (!event.read) void markRead(event.id);
    if (event.link) {
      setOpen(false);
      navigate(event.link);
    }
  };

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          className="relative"
          aria-label={
            unread > 0
              ? t("inbox.inboxBell.openUnread", { count: unread })
              : t("inbox.inboxBell.open")
          }
        >
          <BellIcon />
          {unread > 0 && (
            <span
              aria-hidden
              className="absolute -top-0.5 -right-0.5 min-w-4 rounded-full bg-primary px-1 text-[10px] leading-4 font-medium text-primary-foreground"
            >
              {unread > 99 ? "99+" : unread}
            </span>
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-96 gap-3 p-3">
        <div className="flex items-center gap-2">
          <h2 className="font-medium">{t("inbox.inboxBell.title")}</h2>
          <Button
            variant="ghost"
            size="sm"
            className="ml-auto"
            disabled={unread === 0}
            onClick={() => void markAllRead()}
          >
            {t("inbox.inboxBell.markAllRead")}
          </Button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <ToggleGroup
            type="single"
            size="sm"
            variant="outline"
            value={filter}
            onValueChange={(value) => value && setFilter(value as InboxFilter)}
            aria-label={t("inbox.inboxBell.filterByKind")}
          >
            {inboxFilters.map((f) => (
              <ToggleGroupItem key={f} value={f}>
                {t(FILTER_LABELS[f])}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <Switch
              id="inbox-unread-only"
              size="sm"
              checked={unreadOnly}
              onCheckedChange={setUnreadOnly}
            />
            <label htmlFor="inbox-unread-only">{t("inbox.inboxBell.unreadOnly")}</label>
          </span>
        </div>
        {error && <p className="text-xs text-destructive">{error}</p>}
        {shown.length === 0 ? (
          <p className="py-6 text-center text-muted-foreground">{t("inbox.inboxBell.empty")}</p>
        ) : (
          <ul className="-mx-1 flex max-h-96 flex-col gap-1 overflow-y-auto">
            {shown.map((event) => (
              <li
                key={event.id}
                className="flex flex-col gap-1 rounded-md px-2 py-1.5 hover:bg-muted/50"
                aria-label={event.title}
              >
                <div className="flex items-center gap-2">
                  {!event.read && (
                    <span
                      className="size-1.5 shrink-0 rounded-full bg-primary"
                      title={t("inbox.inboxBell.unread")}
                    />
                  )}
                  <button
                    type="button"
                    className="min-w-0 flex-1 truncate text-left font-medium"
                    onClick={() => openEvent(event)}
                  >
                    {event.title}
                  </button>
                  <span className="shrink-0 text-xs text-muted-foreground">
                    {t(KIND_LABELS[event.kind])}
                  </span>
                </div>
                <div className="flex items-center gap-1">
                  {canAnswer(event) && (
                    <>
                      <Button size="sm" onClick={() => answer(event, "approve")}>
                        {t("inbox.inboxBell.approve")}
                      </Button>
                      <Button size="sm" variant="outline" onClick={() => answer(event, "deny")}>
                        {t("inbox.inboxBell.deny")}
                      </Button>
                    </>
                  )}
                  {!event.read && (
                    <Button
                      size="sm"
                      variant="ghost"
                      className="ml-auto"
                      onClick={() => void markRead(event.id)}
                    >
                      {t("inbox.inboxBell.markRead")}
                    </Button>
                  )}
                </div>
              </li>
            ))}
          </ul>
        )}
      </PopoverContent>
    </Popover>
  );
}
