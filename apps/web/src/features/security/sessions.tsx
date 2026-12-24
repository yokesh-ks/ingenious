import { Link } from "@tanstack/react-router";
import { relative, t } from "@/i18n";
import type { SecuritySession, SessionPullRequest } from "@/protocol";
import { useSecuritySessions } from "./api";
import { StateBadge } from "./scans";

function prLabel(pr: SessionPullRequest): string {
  const number = String(pr.number);
  switch (pr.state) {
    case "open":
      return t("security.sessions.pr.open", { number });
    case "draft":
      return t("security.sessions.pr.draft", { number });
    case "merged":
      return t("security.sessions.pr.merged", { number });
    case "closed":
      return t("security.sessions.pr.closed", { number });
  }
}

function Row({ session }: { session: SecuritySession }) {
  const pr = session.pull_request;
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border border-line px-3 py-2">
      <span className="text-xs font-medium text-ink-muted">
        {session.kind === "fix"
          ? t("security.sessions.kind.fix")
          : t("security.sessions.kind.scan")}
      </span>
      <span className="font-medium">{session.title}</span>
      <span className="text-xs text-ink-muted">
        {session.finding_title
          ? t("security.sessions.fixes", {
              finding: session.finding_title,
              when: relative(session.created_at),
            })
          : t("security.sessions.started", { when: relative(session.created_at) })}
      </span>
      {pr && (
        <a href={pr.url} target="_blank" rel="noreferrer" className="no-underline">
          <StateBadge
            state={pr.state === "merged" ? "done" : pr.state === "closed" ? "other" : "running"}
            label={prLabel(pr)}
          />
        </a>
      )}
      {session.project_id && (
        <Link
          to="/repositories/$id/sessions/$sessionId"
          params={{ id: session.project_id, sessionId: session.session_id }}
          className="ml-auto text-sm text-cobalt underline-offset-2 hover:underline"
        >
          {t("security.sessions.open")}
        </Link>
      )}
    </li>
  );
}

/** Sessions that scanned or fixed something, running ones first. */
export function Sessions() {
  const sessions = useSecuritySessions();
  const all = sessions.data ?? [];
  if (sessions.isPending)
    return (
      <p role="status" className="text-sm text-ink-muted">
        {t("common.loading")}
      </p>
    );
  if (all.length === 0)
    return (
      <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
        {t("security.empty.sessions")}
      </p>
    );
  const groups = [
    [t("security.sessions.active"), all.filter((s) => s.running)],
    [t("security.sessions.past"), all.filter((s) => !s.running)],
  ] as const;
  return (
    <div className="flex flex-col gap-4">
      {groups.map(([label, list]) =>
        list.length === 0 ? null : (
          <section key={label} aria-label={label} className="flex flex-col gap-2">
            <h3 className="text-sm font-medium">{label}</h3>
            <ul className="flex flex-col gap-2">
              {list.map((s) => (
                <Row key={s.session_id} session={s} />
              ))}
            </ul>
          </section>
        ),
      )}
    </div>
  );
}
