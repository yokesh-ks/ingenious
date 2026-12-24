import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FolderOpen, History, Trash2 } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { Switch } from "@/components/ui/switch";
import { hostKeys, useHost } from "@/host";
import { dateTime, relative, t } from "@/i18n";
import type {
  FileContent,
  FileList,
  Skill,
  SkillSource,
  SkillVersion,
  SkillVersionDetail,
} from "@/protocol";
import { Problem, Reading } from "./parts";

const enc = encodeURIComponent;
const skillPath = (id: string) => `/api/skills/${enc(id)}`;
const NONE = "__none__";

export function sourceLabel(skill: Skill): string {
  const kinds: Record<SkillSource, () => string> = {
    project: () =>
      skill.project
        ? t("settings.skillsSection.projectSource", { project: skill.project })
        : t("settings.skillSource.project"),
    user: () => t("settings.skillSource.user"),
    built_in: () => t("settings.skillSource.builtIn"),
  };
  return kinds[skill.source]();
}

function Files({ skill, onClose }: { skill: Skill; onClose: () => void }) {
  const host = useHost();
  const files = useQuery({
    queryKey: hostKeys.detail("skill-files", skill.id),
    queryFn: () => host.get<FileList>(`${skillPath(skill.id)}/files`),
  });
  const [file, setFile] = useState<string | null>(null);
  const content = useQuery({
    queryKey: hostKeys.detail("skill-file", `${skill.id}:${file}`),
    queryFn: () => host.get<FileContent>(`${skillPath(skill.id)}/file?path=${enc(file ?? "")}`),
    enabled: file !== null,
  });
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        className="flex w-full flex-col sm:max-w-3xl"
        aria-label={t("settings.skillsSection.filesOfTheSkill", { name: skill.name })}
      >
        <SheetHeader>
          <SheetTitle>
            {t("settings.skillsSection.filesOfTheSkill", { name: skill.name })}
          </SheetTitle>
        </SheetHeader>
        <div className="flex min-h-0 flex-1 gap-3 px-4 pb-4">
          <ul
            aria-label={t("settings.skillsSection.skillFiles")}
            className="flex w-56 shrink-0 flex-col gap-0.5 overflow-auto"
          >
            {(files.data?.files ?? []).map((f) => (
              <li key={f}>
                <button
                  type="button"
                  aria-current={f === file ? "true" : undefined}
                  onClick={() => setFile(f)}
                  className="w-full truncate rounded px-2 py-1 text-left font-mono text-xs hover:bg-surface-sunken aria-[current=true]:bg-surface-sunken"
                >
                  {f}
                </button>
              </li>
            ))}
          </ul>
          <pre className="min-w-0 flex-1 overflow-auto rounded-md bg-surface-sunken p-3 font-mono text-xs whitespace-pre-wrap">
            {content.data?.content ?? ""}
          </pre>
        </div>
      </SheetContent>
    </Sheet>
  );
}

function versionLabel(v: SkillVersion): string {
  if (v.restored_from)
    return t("settings.skillVersions.restoredFrom", { when: relative(v.saved_at) });
  if (v.session_title) return t("settings.skillVersions.savedIn", { session: v.session_title });
  if (v.session_id)
    return t("settings.skillVersions.savedIn", {
      session: t("settings.skillVersions.aDeletedSession"),
    });
  return t("settings.skillVersions.original");
}

function Versions({ skill, onClose }: { skill: Skill; onClose: () => void }) {
  const host = useHost();
  const queries = useQueryClient();
  const versions = useQuery({
    queryKey: hostKeys.detail("skill-versions", skill.id),
    queryFn: () => host.get<SkillVersion[]>(`${skillPath(skill.id)}/versions`),
  });
  const [chosen, setChosen] = useState<string | null>(null);
  const [against, setAgainst] = useState<string>(NONE);
  const list = versions.data ?? [];
  const current = chosen ?? list[0]?.id ?? null;
  const detail = useQuery({
    queryKey: hostKeys.detail("skill-version", `${skill.id}:${current}:${against}`),
    queryFn: () =>
      host.get<SkillVersionDetail>(
        `${skillPath(skill.id)}/versions/${enc(current ?? "")}${against === NONE ? "" : `?against=${enc(against)}`}`,
      ),
    enabled: current !== null,
  });
  const restore = useMutation({
    mutationFn: (id: string) =>
      host.post<SkillVersion>(`${skillPath(skill.id)}/versions/${enc(id)}/restore`, {}),
    onSuccess: () =>
      void queries.invalidateQueries({ queryKey: hostKeys.detail("skill-versions", skill.id) }),
  });
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        className="flex w-full flex-col sm:max-w-3xl"
        aria-label={t("settings.skillVersions.versionsOfTheSkill", { name: skill.name })}
      >
        <SheetHeader>
          <SheetTitle>{t("settings.skillVersions.versionsOf", { name: skill.name })}</SheetTitle>
        </SheetHeader>
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto px-4 pb-4">
          {list.length === 0 ? (
            <p className="text-sm text-ink-muted">
              {t("settings.skillVersions.noSavedVersionsYetEach")}
            </p>
          ) : (
            <>
              <ul
                aria-label={t("settings.skillVersions.skillVersions")}
                className="flex flex-col divide-y divide-line rounded-lg border border-line"
              >
                {list.map((v, i) => (
                  <li key={v.id} className="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
                    <button
                      type="button"
                      className="flex-1 text-left"
                      aria-current={v.id === current ? "true" : undefined}
                      onClick={() => setChosen(v.id)}
                    >
                      <span className={v.id === current ? "font-medium" : undefined}>
                        {versionLabel(v)}
                      </span>
                      <span className="ml-2 text-xs text-ink-faint">{dateTime(v.saved_at)}</span>
                    </button>
                    {i === 0 ? (
                      <Badge variant="secondary">{t("settings.skillVersions.current")}</Badge>
                    ) : (
                      skill.source !== "built_in" && (
                        <Button
                          size="xs"
                          variant="outline"
                          aria-label={t("settings.skillVersions.restoreTheVersionFrom", {
                            value: dateTime(v.saved_at),
                          })}
                          disabled={restore.isPending}
                          onClick={() => restore.mutate(v.id)}
                        >
                          {t("settings.skillVersions.restore")}
                        </Button>
                      )
                    )}
                  </li>
                ))}
              </ul>
              {restore.isSuccess && (
                <p role="status" className="text-sm text-done">
                  {t("settings.skillVersions.restored")}
                </p>
              )}
              <div className="flex items-center gap-2 text-sm">
                <span className="text-ink-muted">{t("settings.skillVersions.compareWith")}</span>
                <Select value={against} onValueChange={setAgainst}>
                  <SelectTrigger
                    size="sm"
                    className="w-64"
                    aria-label={t("settings.skillVersions.compareWith")}
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value={NONE}>{t("settings.skillVersions.nothing")}</SelectItem>
                    {list
                      .filter((v) => v.id !== current)
                      .map((v) => (
                        <SelectItem key={v.id} value={v.id}>
                          {dateTime(v.saved_at)}
                        </SelectItem>
                      ))}
                  </SelectContent>
                </Select>
              </div>
              {detail.data && (
                <pre className="overflow-auto rounded-md bg-surface-sunken p-3 font-mono text-xs whitespace-pre-wrap">
                  {against === NONE
                    ? detail.data.files.map((f) => `# ${f.path}\n${f.content}`).join("\n\n")
                    : detail.data.diff}
                </pre>
              )}
            </>
          )}
          <Problem error={restore.error} />
        </div>
      </SheetContent>
    </Sheet>
  );
}

/** Skills the agent can use: turn each on or off, read its files and versions, or delete it. */
export function Skills() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.list("skills");
  const list = useQuery({ queryKey: key, queryFn: () => host.get<Skill[]>("/api/skills") });
  const toggle = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      host.patch<Skill>(skillPath(id), { enabled }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const remove = useMutation({
    mutationFn: (id: string) => host.delete(skillPath(id)),
    onSuccess: () => void queries.invalidateQueries({ queryKey: key }),
  });
  const [files, setFiles] = useState<Skill | null>(null);
  const [versions, setVersions] = useState<Skill | null>(null);
  const [deleting, setDeleting] = useState<Skill | null>(null);
  if (!list.data) return <Reading text={t("settings.skillsSection.loadingSkills")} />;
  if (list.data.length === 0)
    return <p className="text-sm text-ink-muted">{t("settings.skillsSection.noSkillsYetAddA")}</p>;
  return (
    <section aria-label={t("settings.skillsSection.skills")} className="flex flex-col gap-2">
      <ul className="flex flex-col divide-y divide-line rounded-lg border border-line">
        {list.data.map((s) => (
          <li key={s.id} className="flex items-start gap-3 px-4 py-3">
            <Switch
              checked={s.enabled}
              aria-label={t("settings.skillsSection.useTheSkill", { name: s.name })}
              onCheckedChange={(enabled) => toggle.mutate({ id: s.id, enabled })}
              className="mt-0.5"
            />
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{s.name}</span>
                <Badge variant="outline">{sourceLabel(s)}</Badge>
              </span>
              <span className="text-sm text-ink-muted">{s.description}</span>
            </div>
            <div className="flex shrink-0 gap-1">
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("settings.skillsSection.filesOfTheSkill", { name: s.name })}
                onClick={() => setFiles(s)}
              >
                <FolderOpen />
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("settings.skillsSection.versionsOfTheSkill", { name: s.name })}
                onClick={() => setVersions(s)}
              >
                <History />
              </Button>
              {s.source !== "built_in" && (
                <Button
                  size="icon-sm"
                  variant="ghost"
                  className="text-fault"
                  aria-label={t("settings.skillsSection.deleteTheSkill", { name: s.name })}
                  onClick={() => setDeleting(s)}
                >
                  <Trash2 />
                </Button>
              )}
            </div>
          </li>
        ))}
      </ul>
      <Problem error={toggle.error ?? remove.error} />
      {files && <Files skill={files} onClose={() => setFiles(null)} />}
      {versions && <Versions skill={versions} onClose={() => setVersions(null)} />}
      <AlertDialog open={deleting !== null} onOpenChange={(o) => !o && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {deleting && t("settings.skillsSection.deleteTheSkill", { name: deleting.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {deleting &&
                t("settings.skillsSection.thisRemovesItsFolderAnd", { path: deleting.path })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => deleting && remove.mutate(deleting.id)}
            >
              {t("common.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
