import { Link } from "@tanstack/react-router";
import { Play, Square, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { relative, t, time } from "@/i18n";
import type { WorkItem, WorkSessionStatus } from "@/protocol";
import { useCustomers, useItemCustomers, useItemSessions, useWorkLogs } from "./api-more";
import { formatMinutes } from "./timesheet-page";

function statusLabel(status: WorkSessionStatus): string {
  switch (status) {
    case "running":
      return t("work.sessions.running");
    case "needs_input":
      return t("work.sessions.needsInput");
    case "review":
      return t("work.sessions.review");
    case "done":
      return t("work.sessions.done");
    case "idle":
      return t("work.sessions.idle");
  }
}

/** Time on the item: a timer, entries written by hand and the total. */
export function ItemTime({ item }: { item: WorkItem }) {
  const { logs, add, timer, remove } = useWorkLogs(item.id);
  const [minutes, setMinutes] = useState("");
  const [note, setNote] = useState("");
  const data = logs.data;
  const running = data?.entries.find((e) => e.running) ?? null;
  return (
    <section
      aria-label={t("work.worklog.title")}
      className="flex flex-col gap-2 border-t border-line pt-4"
    >
      <div className="flex items-center gap-2">
        <h3 className="flex-1 text-sm font-medium">{t("work.worklog.title")}</h3>
        {data && (
          <span className="text-xs text-ink-muted">
            {t("work.worklog.total", { time: formatMinutes(data.total_minutes) })}
          </span>
        )}
        <Button
          size="sm"
          variant={running ? "secondary" : "outline"}
          className="gap-1.5"
          onClick={() => timer.mutate(running !== null)}
        >
          {running ? <Square aria-hidden /> : <Play aria-hidden />}
          {running ? t("work.worklog.stop") : t("work.worklog.start")}
        </Button>
      </div>
      {running && (
        <p className="text-xs text-live">
          {t("work.worklog.runningSince", { time: time(Number(running.started_at)) })}
        </p>
      )}
      {data && data.entries.filter((e) => !e.running).length > 0 ? (
        <ul className="flex flex-col gap-1 text-sm">
          {data.entries
            .filter((e) => !e.running)
            .map((e) => (
              <li key={e.id} className="flex items-center gap-2">
                <span className="w-14 tabular-nums">{formatMinutes(e.minutes)}</span>
                <span className="flex-1 truncate text-ink-muted">{e.note}</span>
                <span className="text-xs text-ink-faint">{relative(Number(e.started_at))}</span>
                <Button
                  size="icon-xs"
                  variant="ghost"
                  aria-label={t("work.worklog.remove")}
                  onClick={() => remove.mutate(e.id)}
                >
                  <X />
                </Button>
              </li>
            ))}
        </ul>
      ) : (
        <p className="text-sm text-ink-muted">{t("work.worklog.none")}</p>
      )}
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          const value = Number(minutes);
          if (!Number.isInteger(value) || value <= 0) return;
          add.mutate(
            { minutes: value, note },
            {
              onSuccess: () => {
                setMinutes("");
                setNote("");
              },
            },
          );
        }}
      >
        <Input
          aria-label={t("work.worklog.minutesLabel")}
          placeholder={t("work.worklog.minutesLabel")}
          inputMode="numeric"
          value={minutes}
          onChange={(e) => setMinutes(e.target.value)}
          className="h-8 w-24"
        />
        <Input
          aria-label={t("work.worklog.note")}
          placeholder={t("work.worklog.note")}
          value={note}
          onChange={(e) => setNote(e.target.value)}
          className="h-8"
        />
        <Button size="sm" variant="outline" type="submit">
          {t("work.worklog.add")}
        </Button>
      </form>
    </section>
  );
}

/** The customers the item is for, and linking more. */
export function ItemCustomers({ item }: { item: WorkItem }) {
  const { linked, link, unlink } = useItemCustomers(item.id);
  const all = useCustomers();
  const linkedList = linked.data ?? [];
  const rest = (all.list.data ?? []).filter((c) => !linkedList.some((l) => l.id === c.id));
  return (
    <section
      aria-label={t("work.customers.title")}
      className="flex flex-col gap-2 border-t border-line pt-4"
    >
      <h3 className="text-sm font-medium">{t("work.customers.title")}</h3>
      {linkedList.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("work.customers.noneLinked")}</p>
      ) : (
        <ul className="flex flex-col gap-1 text-sm">
          {linkedList.map((c) => (
            <li key={c.id} className="flex items-center gap-2">
              <span className="flex-1">{c.name}</span>
              <span className="text-xs text-ink-muted">{c.company}</span>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t("work.customers.unlink", { name: c.name })}
                onClick={() => unlink.mutate(c.id)}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      {all.list.data && all.list.data.length === 0 ? (
        <p className="text-xs text-ink-faint">{t("work.customers.addFirst")}</p>
      ) : (
        rest.length > 0 && (
          <Select value="" onValueChange={(id) => link.mutate(id)}>
            <SelectTrigger size="sm" aria-label={t("work.customers.link")} className="w-56">
              <SelectValue placeholder={t("work.customers.link")} />
            </SelectTrigger>
            <SelectContent>
              {rest.map((c) => (
                <SelectItem key={c.id} value={c.id}>
                  {c.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )
      )}
    </section>
  );
}

/** Sessions started from the item, with where each stands. */
export function ItemSessions({ item }: { item: WorkItem }) {
  const { sessions, start } = useItemSessions(item.id);
  const list = sessions.data ?? [];
  const top = list.filter((s) => !s.parent_session_id);
  return (
    <section
      aria-label={t("work.sessions.heading")}
      className="flex flex-col gap-2 border-t border-line pt-4"
    >
      <div className="flex items-center gap-2">
        <h3 className="flex-1 text-sm font-medium">{t("work.sessions.heading")}</h3>
        <Button
          size="sm"
          variant="outline"
          disabled={!item.project_id || start.isPending}
          onClick={() => start.mutate(null)}
        >
          {t("work.sessions.start")}
        </Button>
      </div>
      {!item.project_id && (
        <p className="text-xs text-ink-faint">{t("work.sessions.needsRepository")}</p>
      )}
      {sessions.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("work.sessions.reading")}
        </p>
      ) : top.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("work.sessions.none")}</p>
      ) : (
        <ul className="flex flex-col gap-2 text-sm">
          {top.map((s) => {
            const subs = list.filter((x) => x.parent_session_id === s.session.id);
            return (
              <li key={s.session.id} className="flex flex-col gap-1">
                <div className="flex items-center gap-2">
                  {s.session.project_id ? (
                    <Link
                      to="/repositories/$id/sessions/$sessionId"
                      params={{ id: s.session.project_id, sessionId: s.session.id }}
                      className="flex-1 truncate hover:underline"
                    >
                      {s.session.title || t("web.chat.untitled")}
                    </Link>
                  ) : (
                    <span className="flex-1 truncate">{s.session.title}</span>
                  )}
                  <span className="text-xs text-ink-muted">{statusLabel(s.status)}</span>
                  <Button size="xs" variant="ghost" onClick={() => start.mutate(s.session.id)}>
                    {t("work.sessions.startSub")}
                  </Button>
                </div>
                {subs.length > 0 && (
                  <ul
                    aria-label={t("work.sessions.subSessions")}
                    className="ml-4 flex flex-col gap-1 border-l border-line pl-3"
                  >
                    {subs.map((sub) => (
                      <li key={sub.session.id} className="flex gap-2 text-xs">
                        <span className="flex-1 truncate">{sub.session.title}</span>
                        <span className="text-ink-muted">{statusLabel(sub.status)}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
