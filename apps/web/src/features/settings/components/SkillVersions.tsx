import { useCallback, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Skill, SkillVersion, SkillVersionDetail } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import DiffView from "@/features/git/components/DiffView";
import { t } from "@/i18n";

const when = (ms: number) =>
  new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

/** What saved a version, as its row says it. */
function origin(version: SkillVersion, all: SkillVersion[]): string {
  if (version.restored_from) {
    const from = all.find((v) => v.id === version.restored_from);
    return from
      ? t("settings.skillVersions.restoredFrom", { when: when(from.saved_at) })
      : t("settings.skillVersions.restored");
  }
  if (version.session_id) {
    return t("settings.skillVersions.savedIn", {
      session: version.session_title ?? t("settings.skillVersions.aDeletedSession"),
    });
  }
  return t("settings.skillVersions.original");
}

/** A skill's saved versions (PRD §6.1 Skills), newest first, each with its
 * date and the session that saved it. The chosen one shows as a diff from
 * the version before it, or from another the user picks, and an earlier
 * one can be restored; restoring saves it as a new version. */
export default function SkillVersions({ skill, onClose }: { skill: Skill; onClose: () => void }) {
  const [versions, setVersions] = useState<SkillVersion[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [against, setAgainst] = useState<string | null>(null);
  const [detail, setDetail] = useState<SkillVersionDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    (select?: string) =>
      api.skillVersions(skill.id).then(
        (found) => {
          setVersions(found);
          setChosen(select ?? found[found.length - 1]?.id ?? null);
          setAgainst(null);
        },
        (err: Error) => setError(err.message),
      ),
    [skill.id],
  );

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    if (!chosen) return;
    let cancelled = false;
    setDetail(null);
    api.skillVersion(skill.id, chosen, against ?? undefined).then(
      (found) => !cancelled && setDetail(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, [skill.id, chosen, against]);

  const restore = (version: SkillVersion) => {
    setBusy(true);
    setError(null);
    api
      .restoreSkillVersion(skill.id, version.id)
      .then(
        (saved) => load(saved.id),
        (err: Error) => setError(err.message),
      )
      .finally(() => setBusy(false));
  };

  const current = versions?.[versions.length - 1]?.id;
  const newestFirst = versions ? [...versions].reverse() : [];
  const others = newestFirst.filter((v) => v.id !== chosen);

  return (
    <section
      aria-label={t("settings.skillVersions.versionsOfTheSkill", { name: skill.name })}
      className="flex flex-col gap-2 rounded-lg border p-3"
    >
      <div className="flex items-center justify-between gap-2">
        <h3 className="truncate text-sm font-medium">
          {t("settings.skillVersions.versionsOf", { name: skill.name })}
        </h3>
        <Button variant="ghost" size="sm" onClick={onClose}>
          {t("common.close")}
        </Button>
      </div>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {versions?.length === 0 && (
        <p className="text-sm text-muted-foreground">
          {t("settings.skillVersions.noSavedVersionsYetEach")}
        </p>
      )}
      {versions && versions.length > 0 && (
        <div className="flex min-h-0 flex-col gap-3 md:flex-row">
          <ul
            aria-label={t("settings.skillVersions.skillVersions")}
            className="flex shrink-0 flex-col gap-1 md:w-64"
          >
            {newestFirst.map((version) => (
              <li key={version.id}>
                <div
                  className={`flex items-center gap-2 rounded-md p-2 ${
                    version.id === chosen ? "bg-muted" : ""
                  }`}
                >
                  <button
                    type="button"
                    className="min-w-0 flex-1 text-left"
                    aria-current={version.id === chosen}
                    onClick={() => {
                      setChosen(version.id);
                      setAgainst(null);
                    }}
                  >
                    <span className="flex items-center gap-2 text-sm">
                      {when(version.saved_at)}
                      {version.id === current && (
                        <Badge variant="secondary">{t("settings.skillVersions.current")}</Badge>
                      )}
                    </span>
                    <span className="block truncate text-xs text-muted-foreground">
                      {origin(version, versions)}
                    </span>
                  </button>
                  {version.id !== current && skill.source !== "built_in" && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={busy}
                      aria-label={t("settings.skillVersions.restoreTheVersionFrom", {
                        value: when(version.saved_at),
                      })}
                      onClick={() => restore(version)}
                    >
                      {t("settings.skillVersions.restore")}
                    </Button>
                  )}
                </div>
              </li>
            ))}
          </ul>
          <div className="flex min-w-0 flex-1 flex-col gap-2">
            {others.length > 0 && (
              <label className="flex items-center gap-2 text-xs text-muted-foreground">
                {t("settings.skillVersions.compareWith")}
                <select
                  className="rounded-md border bg-background px-2 py-1 text-xs"
                  value={against ?? detail?.compared_with ?? ""}
                  onChange={(event) => setAgainst(event.target.value || null)}
                >
                  {!detail?.compared_with && against === null && (
                    <option value="">{t("settings.skillVersions.nothing")}</option>
                  )}
                  {others.map((v) => (
                    <option key={v.id} value={v.id}>
                      {when(v.saved_at)}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {detail && (
              <div className="max-h-[60vh] min-h-0 overflow-auto">
                <DiffView diff={detail.diff} />
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
