import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import type { Project, Session } from "@/protocol";
import { Problem, Reading } from "./parts";

const enc = encodeURIComponent;
type Archived = { group: string; session: Session };

/** Archived sessions under each repository, then archived chats. */
export function groupArchived(rows: Archived[]): Array<[string, Session[]]> {
  const groups = new Map<string, Session[]>();
  for (const r of rows) groups.set(r.group, [...(groups.get(r.group) ?? []), r.session]);
  return [...groups.entries()].map(([g, list]) => [
    g,
    list.toSorted((a, b) => b.updated_at - a.updated_at),
  ]);
}

export function ArchivedSessions() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.list("archived-sessions");
  const list = useQuery({
    queryKey: key,
    queryFn: async () => {
      const projects = await host.get<Project[]>("/api/repositories");
      const lists = await Promise.all(
        projects.map((p) => host.get<Session[]>(`/api/repositories/${enc(p.id)}/sessions`)),
      );
      const found: Archived[] = projects.flatMap((p, i) =>
        (lists[i] ?? []).filter((s) => s.archived).map((session) => ({ group: p.name, session })),
      );
      for (const s of await host.get<Session[]>("/api/chats"))
        if (s.archived) found.push({ group: t("common.chats"), session: s });
      return found;
    },
  });
  const refresh = () => {
    void queries.invalidateQueries({ queryKey: key });
    void queries.invalidateQueries({ queryKey: hostKeys.all("chats") });
  };
  const restore = useMutation({
    mutationFn: (id: string) =>
      host.patch<Session>(`/api/sessions/${enc(id)}`, { archived: false }),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => host.delete(`/api/sessions/${enc(id)}`),
    onSuccess: refresh,
  });
  if (list.error)
    return (
      <Problem
        error={t("settings.archivedSessionsPage.failedToLoadArchivedSessions", {
          error: list.error.message,
        })}
      />
    );
  if (!list.data)
    return <Reading text={t("settings.archivedSessionsPage.loadingArchivedSessions")} />;
  if (list.data.length === 0)
    return (
      <div className="flex flex-col gap-1 rounded-lg border border-dashed border-line-strong p-6 text-center">
        <p className="font-medium">{t("settings.archivedSessionsPage.noArchivedSessions")}</p>
        <p className="text-sm text-ink-muted">
          {t("settings.archivedSessionsPage.sessionsYouArchiveWillAppear")}
        </p>
      </div>
    );
  return (
    <div className="flex flex-col gap-5">
      {groupArchived(list.data).map(([group, sessions]) => (
        <section key={group} aria-label={group} className="flex flex-col gap-2">
          <h3 className="text-sm font-medium">{group}</h3>
          <ul className="flex flex-col divide-y divide-line rounded-lg border border-line">
            {sessions.map((s) => (
              <li key={s.id} className="flex flex-wrap items-center gap-3 px-4 py-2.5">
                <span className="flex-1 text-sm font-medium">{s.title}</span>
                <span className="text-xs text-ink-faint">
                  {t("settings.archivedSessionsPage.archived", { value: relative(s.updated_at) })}
                </span>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={restore.isPending}
                  onClick={() => restore.mutate(s.id)}
                >
                  {t("settings.archivedSessionsPage.restore")}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-fault"
                  disabled={remove.isPending}
                  onClick={() => {
                    const ask =
                      s.kind === "chat"
                        ? t("settings.archivedSessionsPage.confirmDeleteChat", { title: s.title })
                        : t("settings.archivedSessionsPage.confirmDelete", { title: s.title });
                    if (window.confirm(ask)) remove.mutate(s.id);
                  }}
                >
                  {t("common.delete")}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      <Problem error={restore.error ?? remove.error} />
    </div>
  );
}
