import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { Skill, SkillSource } from "@/api/types";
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
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { CodeViewer, MarkdownViewer } from "@/features/workspace-panel/components/file-viewers";
import { type MessageKey, t } from "@/i18n";
import SkillVersions from "./SkillVersions";

const SOURCES: Record<SkillSource, MessageKey> = {
  user: "settings.skillSource.user",
  project: "settings.skillSource.project",
  built_in: "settings.skillSource.builtIn",
};

/** Where a skill comes from, as its row names it. */
export function sourceLabel(skill: Skill): string {
  return skill.source === "project" && skill.project
    ? t("settings.skillsSection.projectSource", { project: skill.project })
    : t(SOURCES[skill.source]);
}

/** The installed skills (PRD §6.1 Skills, §6.2 Settings): each with its
 * source, a switch that turns it on or off, its files, its saved versions,
 * and a delete that asks first. A built-in skill cannot be deleted. */
export default function SkillsSection() {
  const [skills, setSkills] = useState<Skill[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [opened, setOpened] = useState<Skill | null>(null);
  const [versionsOf, setVersionsOf] = useState<Skill | null>(null);
  const [deleting, setDeleting] = useState<Skill | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api.skills().then(
      (found) => !cancelled && setSkills(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const setEnabled = (skill: Skill, enabled: boolean) => {
    setActionError(null);
    api.setSkillEnabled(skill.id, enabled).then(
      (saved) => setSkills((all) => (all ?? []).map((s) => (s.id === skill.id ? saved : s))),
      (err: Error) => setActionError(err.message),
    );
  };

  const remove = (skill: Skill) => {
    setBusy(true);
    setActionError(null);
    api
      .deleteSkill(skill.id)
      .then(
        () => {
          setSkills((all) => (all ?? []).filter((s) => s.id !== skill.id));
          if (opened?.id === skill.id) setOpened(null);
          if (versionsOf?.id === skill.id) setVersionsOf(null);
        },
        (err: Error) => setActionError(err.message),
      )
      .finally(() => {
        setBusy(false);
        setDeleting(null);
      });
  };

  if (error) return <p className="text-sm text-destructive">{error}</p>;
  if (!skills)
    return (
      <p className="text-sm text-muted-foreground">{t("settings.skillsSection.loadingSkills")}</p>
    );
  if (skills.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">{t("settings.skillsSection.noSkillsYetAddA")}</p>
    );
  }

  return (
    <>
      {actionError && (
        <p role="alert" className="text-sm text-destructive">
          {actionError}
        </p>
      )}
      <ul aria-label={t("settings.skillsSection.skills")} className="flex flex-col gap-2">
        {skills.map((skill) => (
          <li key={skill.id} className="flex items-center gap-3 rounded-lg border p-3">
            <div className="min-w-0 flex-1">
              <p className="flex items-center gap-2 text-sm font-medium">
                <span className="truncate font-mono">{skill.name}</span>
                <Badge variant="secondary">{sourceLabel(skill)}</Badge>
              </p>
              <p className="line-clamp-2 text-xs text-muted-foreground">{skill.description}</p>
              <p className="truncate text-xs text-muted-foreground">{skill.path}</p>
            </div>
            <Switch
              checked={skill.enabled}
              onCheckedChange={(enabled) => setEnabled(skill, enabled)}
              aria-label={t("settings.skillsSection.useTheSkill", { name: skill.name })}
            />
            <Button variant="outline" size="sm" onClick={() => setOpened(skill)}>
              {t("common.open")}
            </Button>
            {skill.source !== "built_in" && (
              <Button
                variant="outline"
                size="sm"
                aria-label={t("settings.skillsSection.versionsOfTheSkill", { name: skill.name })}
                onClick={() => setVersionsOf(skill)}
              >
                {t("settings.skillsSection.versions")}
              </Button>
            )}
            {skill.source !== "built_in" && (
              <Button
                variant="outline"
                size="sm"
                aria-label={t("settings.skillsSection.deleteTheSkill", { name: skill.name })}
                onClick={() => setDeleting(skill)}
              >
                {t("common.delete")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {opened && <SkillFiles key={opened.id} skill={opened} onClose={() => setOpened(null)} />}
      {versionsOf && (
        <SkillVersions key={versionsOf.id} skill={versionsOf} onClose={() => setVersionsOf(null)} />
      )}
      <AlertDialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("settings.skillsSection.deleteTheSkill2", { name: deleting?.name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.skillsSection.thisRemovesItsFolderAnd", { path: deleting?.path })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={busy}
              onClick={(event) => {
                event.preventDefault();
                if (deleting) remove(deleting);
              }}
            >
              {t("common.delete")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

/** A skill's files, `SKILL.md` first, with the chosen one shown by the file
 * tab's viewers. */
function SkillFiles({ skill, onClose }: { skill: Skill; onClose: () => void }) {
  const [files, setFiles] = useState<string[] | null>(null);
  const [path, setPath] = useState("SKILL.md");
  const [content, setContent] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.skillFiles(skill.id).then(
      (list) => !cancelled && setFiles(list.files),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, [skill.id]);

  useEffect(() => {
    let cancelled = false;
    setContent(null);
    setError(null);
    api.skillFile(skill.id, path).then(
      (file) => !cancelled && setContent(file.content),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, [skill.id, path]);

  return (
    <section
      aria-label={t("settings.skillsSection.filesOfTheSkill", { name: skill.name })}
      className="flex flex-col gap-2 rounded-lg border p-3"
    >
      <div className="flex items-center justify-between gap-2">
        <h3 className="truncate font-mono text-sm">
          {skill.path}/{path}
        </h3>
        <Button variant="ghost" size="sm" onClick={onClose}>
          {t("common.close")}
        </Button>
      </div>
      {files && files.length > 1 && (
        <div
          className="flex flex-wrap gap-1"
          role="tablist"
          aria-label={t("settings.skillsSection.skillFiles")}
        >
          {files.map((file) => (
            <Button
              key={file}
              role="tab"
              aria-selected={file === path}
              variant={file === path ? "secondary" : "ghost"}
              size="sm"
              className="font-mono"
              onClick={() => setPath(file)}
            >
              {file}
            </Button>
          ))}
        </div>
      )}
      {error && <p className="text-sm text-destructive">{error}</p>}
      {content !== null && (
        <div className="max-h-[60vh] min-h-0 overflow-auto">
          {path.toLowerCase().endsWith(".md") ? (
            <MarkdownViewer path={path} content={content} />
          ) : (
            <CodeViewer path={path} content={content} wrap />
          )}
        </div>
      )}
    </section>
  );
}
