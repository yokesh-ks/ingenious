import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import type { MemoryEntry, RulesSettings, RuleText } from "@/protocol";
import { Block, Problem, Reading, Saved } from "./parts";

const enc = encodeURIComponent;
export const MAX_RETENTION_DAYS = 3650;
export const MAX_IMPACT_THRESHOLD = 10_000;
const rulesKey = hostKeys.detail("settings", "rules");

/** A whole number from `min` to `max`, or null. */
export function inRange(text: string, min: number, max: number): number | null {
  if (!/^\d+$/.test(text.trim())) return null;
  const n = Number(text.trim());
  return n >= min && n <= max ? n : null;
}

function RuleEditor({
  id,
  title,
  hint,
  rule,
  saveTo,
  useLabel,
}: {
  id: string;
  title: string;
  hint: string;
  rule: RuleText;
  saveTo: string;
  useLabel: string;
}) {
  const host = useHost();
  const queries = useQueryClient();
  const [text, setText] = useState(rule.text);
  const [enabled, setEnabled] = useState(rule.enabled);
  const save = useMutation({
    mutationFn: () => host.put<RulesSettings>(saveTo, { text, enabled }),
    onSuccess: (next) => queries.setQueryData(rulesKey, next),
  });
  return (
    <Block title={title} about={hint}>
      <div className="flex items-center gap-2">
        <Switch
          id={`${id}-on`}
          checked={enabled}
          onCheckedChange={setEnabled}
          aria-label={useLabel}
        />
        <span className="font-mono text-xs text-ink-faint">{rule.path}</span>
      </div>
      <Textarea
        id={id}
        aria-label={title}
        rows={6}
        className="font-mono text-xs"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <div className="flex items-center gap-3">
        <Button size="sm" disabled={save.isPending} onClick={() => save.mutate()}>
          {t("settings.rules.save")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.rules.saved")} />
      </div>
      <Problem error={save.error} />
    </Block>
  );
}

function Repositories({ rules }: { rules: RulesSettings }) {
  const [chosen, setChosen] = useState(rules.projects[0]?.project_id ?? "");
  const project = rules.projects.find((p) => p.project_id === chosen);
  return (
    <section aria-label={t("settings.rules.repositoriesTitle")} className="flex flex-col gap-3">
      <h3 className="font-medium">{t("settings.rules.repositoriesTitle")}</h3>
      {rules.projects.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.rules.noRepositories")}</p>
      ) : (
        <>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="rules-repo">{t("settings.rules.repository")}</Label>
            <Select value={chosen} onValueChange={setChosen}>
              <SelectTrigger id="rules-repo" className="w-64">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {rules.projects.map((p) => (
                  <SelectItem key={p.project_id} value={p.project_id}>
                    {p.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          {project && (
            <RuleEditor
              key={project.project_id}
              id={`rules-${project.project_id}`}
              title={t("settings.rules.repositoryTitle", { name: project.name })}
              hint={t("settings.rules.repositoryHint")}
              rule={{ text: project.text, enabled: project.enabled, path: project.path }}
              saveTo={`/api/settings/rules/projects/${enc(project.project_id)}`}
              useLabel={t("settings.rules.useAria", { name: project.name })}
            />
          )}
        </>
      )}
    </section>
  );
}

function Memory({ rules }: { rules: RulesSettings }) {
  const host = useHost();
  const queries = useQueryClient();
  const [nudges, setNudges] = useState(rules.memory.nudges);
  const [days, setDays] = useState(String(rules.memory.retention_days));
  const [threshold, setThreshold] = useState(String(rules.impact.threshold));
  const [problem, setProblem] = useState<string | null>(null);
  const saveMemory = useMutation({
    mutationFn: (body: { nudges: boolean; retention_days: number }) =>
      host.put<RulesSettings>("/api/settings/memory", body),
    onSuccess: (next) => queries.setQueryData(rulesKey, next),
  });
  const saveImpact = useMutation({
    mutationFn: (value: number) =>
      host.put<RulesSettings>("/api/settings/impact", { threshold: value }),
    onSuccess: (next) => queries.setQueryData(rulesKey, next),
  });
  return (
    <>
      <Block title={t("settings.rules.memoryTitle")}>
        <div className="flex items-start gap-2">
          <Switch id="memory-nudges" checked={nudges} onCheckedChange={setNudges} />
          <Label htmlFor="memory-nudges" className="flex flex-col items-start gap-0.5">
            {t("settings.rules.nudges")}
            <span className="text-xs font-normal text-ink-muted">
              {t("settings.rules.nudgesHint")}
            </span>
          </Label>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="memory-days">{t("settings.rules.retention")}</Label>
          <Input
            id="memory-days"
            inputMode="numeric"
            value={days}
            onChange={(e) => setDays(e.target.value)}
            className="w-28"
          />
          <span className="text-xs text-ink-faint">{t("settings.rules.retentionHint")}</span>
        </div>
        <div className="flex items-center gap-3">
          <Button
            size="sm"
            disabled={saveMemory.isPending}
            onClick={() => {
              const n = inRange(days, 1, MAX_RETENTION_DAYS);
              if (n === null)
                return setProblem(
                  t("settings.rules.retentionInvalid", { max: String(MAX_RETENTION_DAYS) }),
                );
              setProblem(null);
              saveMemory.mutate({ nudges, retention_days: n });
            }}
          >
            {t("settings.rules.save")}
          </Button>
          <Saved show={saveMemory.isSuccess} text={t("settings.rules.saved")} />
        </div>
      </Block>
      <Block title={t("settings.rules.impactTitle")} about={t("settings.rules.impactHint")}>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="impact-threshold">{t("settings.rules.impactThreshold")}</Label>
          <Input
            id="impact-threshold"
            inputMode="numeric"
            value={threshold}
            onChange={(e) => setThreshold(e.target.value)}
            className="w-28"
          />
        </div>
        <div className="flex items-center gap-3">
          <Button
            size="sm"
            disabled={saveImpact.isPending}
            onClick={() => {
              const n = inRange(threshold, 0, MAX_IMPACT_THRESHOLD);
              if (n === null)
                return setProblem(
                  t("settings.rules.impactInvalid", { max: String(MAX_IMPACT_THRESHOLD) }),
                );
              setProblem(null);
              saveImpact.mutate(n);
            }}
          >
            {t("settings.rules.save")}
          </Button>
          <Saved show={saveImpact.isSuccess} text={t("settings.rules.saved")} />
        </div>
      </Block>
      <Problem error={problem ?? saveMemory.error ?? saveImpact.error} />
    </>
  );
}

function Entries() {
  const host = useHost();
  const queries = useQueryClient();
  const key = hostKeys.list("memory-entries");
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<MemoryEntry[]>("/api/settings/memory/entries"),
  });
  const refresh = () => void queries.invalidateQueries({ queryKey: key });
  const add = useMutation({
    mutationFn: (text: string) => host.post<MemoryEntry>("/api/settings/memory/entries", { text }),
    onSuccess: refresh,
  });
  const save = useMutation({
    mutationFn: ({ id, text }: { id: string; text: string }) =>
      host.put<MemoryEntry>(`/api/settings/memory/entries/${enc(id)}`, { text }),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => host.delete(`/api/settings/memory/entries/${enc(id)}`),
    onSuccess: refresh,
  });
  const [draft, setDraft] = useState("");
  const [editing, setEditing] = useState<{ id: string; text: string } | null>(null);
  return (
    <Block title={t("settings.rules.entriesTitle")} about={t("settings.rules.entriesHint")}>
      <form
        aria-label={t("settings.rules.entryNew")}
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (draft.trim()) add.mutate(draft.trim(), { onSuccess: () => setDraft("") });
        }}
      >
        <Input
          aria-label={t("settings.rules.entryNew")}
          placeholder={t("settings.rules.entryPlaceholder")}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <Button type="submit" disabled={!draft.trim() || add.isPending}>
          {t("settings.rules.entryAdd")}
        </Button>
      </form>
      {(list.data ?? []).length === 0 ? (
        <p className="text-sm text-ink-muted">{t("settings.rules.entriesNone")}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line rounded-md border border-line">
          {(list.data ?? []).map((entry) => (
            <li key={entry.id} className="flex flex-col gap-1 px-3 py-2">
              {editing?.id === entry.id ? (
                <div className="flex gap-2">
                  <Input
                    aria-label={t("settings.rules.entryEdit")}
                    value={editing.text}
                    onChange={(e) => setEditing({ id: entry.id, text: e.target.value })}
                  />
                  <Button
                    size="sm"
                    onClick={() => save.mutate(editing, { onSuccess: () => setEditing(null) })}
                  >
                    {t("settings.rules.save")}
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setEditing(null)}>
                    {t("settings.rules.entryCancel")}
                  </Button>
                </div>
              ) : (
                <>
                  <p className="text-sm">{entry.text}</p>
                  <div className="flex items-center gap-2 text-xs text-ink-faint">
                    <span className="flex-1">
                      {entry.session_id
                        ? t("settings.rules.entryByAgent", {
                            when: relative(Number(entry.updated_at)),
                          })
                        : t("settings.rules.entryByYou", {
                            when: relative(Number(entry.updated_at)),
                          })}
                    </span>
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => setEditing({ id: entry.id, text: entry.text })}
                    >
                      {t("settings.rules.entryEdit")}
                    </Button>
                    <Button
                      size="xs"
                      variant="ghost"
                      className="text-fault"
                      onClick={() => remove.mutate(entry.id)}
                    >
                      {t("settings.rules.entryDelete")}
                    </Button>
                  </div>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      <Problem error={add.error ?? save.error ?? remove.error} />
    </Block>
  );
}

/** Global, personal and repository rules, the agent's memory and the impact check. */
export function RulesMemory() {
  const host = useHost();
  const rules = useQuery({
    queryKey: rulesKey,
    queryFn: () => host.get<RulesSettings>("/api/settings/rules"),
  });
  if (!rules.data) return <Reading text={t("settings.rules.loading")} />;
  return (
    <div className="flex flex-col gap-5">
      <p className="text-sm text-ink-muted">{t("settings.rules.intro")}</p>
      <RuleEditor
        id="rules-global"
        title={t("settings.rules.globalTitle")}
        hint={t("settings.rules.globalHint")}
        rule={rules.data.global}
        saveTo="/api/settings/rules/global"
        useLabel={t("settings.rules.useAria", { name: t("settings.rules.globalTitle") })}
      />
      <RuleEditor
        id="rules-preferences"
        title={t("settings.rules.preferencesTitle")}
        hint={t("settings.rules.preferencesHint")}
        rule={rules.data.preferences}
        saveTo="/api/settings/rules/preferences"
        useLabel={t("settings.rules.useAria", { name: t("settings.rules.preferencesTitle") })}
      />
      <Repositories rules={rules.data} />
      <Memory rules={rules.data} />
      <Entries />
    </div>
  );
}
