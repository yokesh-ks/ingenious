import { shellPrefs } from "@/shell/prefs";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useCallback, useEffect } from "react";
import { hostKeys, useHost, useLive } from "@/host";
import { isSessionEvent } from "@/host/events";
import { t } from "@/i18n";
import { usePlatform } from "@/platform";
import type { InboxEvent, InboxKind } from "@/protocol";

/** The inbox list; pushed events patch it in place (see useInbox). */
export const inboxKey = hostKeys.list("inbox");

export const FILTERS = ["all", "attention", "runs", "reviews", "other"] as const;
export type Filter = (typeof FILTERS)[number];

/** The filter group an event kind belongs to. */
export function groupOf(kind: InboxKind): Exclude<Filter, "all"> {
  switch (kind) {
    case "approval_requested":
    case "agent_question":
      return "attention";
    case "run_finished":
    case "run_failed":
      return "runs";
    case "review_completed":
    case "scan_completed":
      return "reviews";
    default:
      return "other";
  }
}

export function filterEvents(
  events: readonly InboxEvent[],
  by: Filter,
  unreadOnly: boolean,
): InboxEvent[] {
  return events.filter((e) => (by === "all" || groupOf(e.kind) === by) && (!unreadOnly || !e.read));
}

/** Puts a new or changed event first, replacing any copy of it. */
export function upsert(events: readonly InboxEvent[], event: InboxEvent): InboxEvent[] {
  return [event, ...events.filter((e) => e.id !== event.id)];
}

/** Whether the inbox can answer the event's approval card itself. */
export const canAnswer = (event: InboxEvent) =>
  event.kind === "approval_requested" &&
  !event.read &&
  event.session_id !== null &&
  event.call_id !== null;

export function kindLabel(kind: InboxKind): string {
  switch (kind) {
    case "approval_requested":
      return t("inbox.inboxBell.kindApproval");
    case "agent_question":
      return t("inbox.inboxBell.kindQuestion");
    case "run_finished":
      return t("inbox.inboxBell.kindRunFinished");
    case "run_failed":
      return t("inbox.inboxBell.kindRunFailed");
    case "review_completed":
      return t("inbox.inboxBell.kindReview");
    case "scan_completed":
      return t("inbox.inboxBell.kindScan");
    case "routine_delivered":
      return t("inbox.inboxBell.kindRoutine");
    case "usage_alert":
      return t("inbox.inboxBell.kindUsage");
    case "capture":
      return t("inbox.inboxBell.kindCapture");
  }
}

/** Kinds that raise a desktop notification when the app is in the background. */
const NOTIFY: ReadonlySet<InboxKind> = new Set([
  "approval_requested",
  "agent_question",
  "usage_alert",
]);

const inBackground = () => document.hidden || !document.hasFocus();

/**
 * The Activity Inbox: events across sessions, bots, routines, reviews and
 * scans, newest first. Pushed events arrive on the socket; answering a card
 * anywhere reloads the list, since the host marks its event read.
 */
export function useInbox() {
  const host = useHost();
  const live = useLive();
  const platform = usePlatform();
  const client = useQueryClient();
  const navigate = useNavigate();
  const list = useQuery({
    queryKey: inboxKey,
    queryFn: () => host.get<InboxEvent[]>("/api/inbox"),
  });

  const setRead = useCallback(
    (id: string | null) =>
      client.setQueryData<InboxEvent[]>(inboxKey, (now) =>
        now?.map((e) => (id === null || e.id === id ? { ...e, read: true } : e)),
      ),
    [client],
  );

  const markRead = useCallback(
    async (id: string) => {
      await host.post(`/api/inbox/${encodeURIComponent(id)}/read`);
      setRead(id);
    },
    [host, setRead],
  );

  const open = useCallback(
    (event: InboxEvent) => {
      if (!event.read) void markRead(event.id).catch(() => undefined);
      if (event.link) void navigate({ to: event.link });
    },
    [markRead, navigate],
  );

  useEffect(
    () =>
      live.onBatch(({ messages, reconnected }) => {
        if (reconnected) void client.invalidateQueries({ queryKey: inboxKey });
        for (const message of messages) {
          if (isSessionEvent(message)) {
            if (message.type === "approval_resolved" || message.type === "question_answered") {
              void client.invalidateQueries({ queryKey: inboxKey });
            }
            continue;
          }
          if (message.type !== "inbox_event") continue;
          const event = message.event;
          client.setQueryData<InboxEvent[]>(inboxKey, (now) => upsert(now ?? [], event));
          if (
            !event.read &&
            NOTIFY.has(event.kind) &&
            inBackground() &&
            shellPrefs().notifications
          ) {
            void platform.notify(
              { title: kindLabel(event.kind), body: event.title, tag: event.id },
              () => open(event),
            );
          }
        }
      }),
    [live, client, platform, open],
  );

  const markAllRead = useCallback(async () => {
    await host.post("/api/inbox/read-all");
    setRead(null);
  }, [host, setRead]);

  const answer = useCallback(
    (event: InboxEvent, decision: "approve" | "deny") => {
      if (!event.session_id || !event.call_id) return;
      live.send({
        type: "answer_approval",
        session_id: event.session_id,
        call_id: event.call_id,
        decision,
      });
      setRead(event.id);
    },
    [live, setRead],
  );

  const events = list.data ?? [];
  return {
    events,
    unread: events.filter((e) => !e.read).length,
    loading: list.isPending,
    markRead,
    markAllRead,
    open,
    answer,
  };
}

/** "3", or "99+" past 99. */
export const badge = (unread: number) => (unread > 99 ? "99+" : String(unread));
