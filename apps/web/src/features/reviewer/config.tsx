import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { t, tn } from "@/i18n";
import type {
  ReviewDefaults,
  ReviewerConfig,
  ReviewGate,
  ReviewOverride,
  ReviewStyle,
  SessionModel,
} from "@/protocol";
import { useModelCatalog } from "../session/composer/api";
import { useConfig, useRepos } from "./api";
import { GATES, gateLabel, STYLES, styleLabel } from "./labels";

const DEFAULT = "__default__";
const INHERIT = "__inherit__";

const lines = (text: string) =>
  text
    .split(/\n|,/)
    .map((l) => l.trim())
    .filter(Boolean);

/** An owner/name repository, as GitHub and GitLab name them. */
export const isRepoName = (text: string) => /^[\w.-]+\/[\w./-]+$/.test(text.trim());

function useModels() {
  const catalog = useModelCatalog();
  return (catalog.data?.providers ?? []).flatMap((p) =>
    p.models.map((m) => ({
      key: `${p.id}/${m.id}`,
      label: `${p.name} · ${m.name}`,
      value: { provider: p.id, model: m.id, effort: "medium" } as SessionModel,
    })),
  );
}

function ModelPick({
  id,
  value,
  onChange,
  inherit,
}: {
  id: string;
  value: string;
  onChange: (key: string) => void;
  inherit?: string;
}) {
  const models = useModels();
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger id={id} className="w-72">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {inherit && (
          <SelectItem value={INHERIT}>
            {t("reviewer.override.inherits", { value: inherit })}
          </SelectItem>
        )}
        <SelectItem value={DEFAULT}>{t("reviewer.config.useDefault")}</SelectItem>
        {models.map((m) => (
          <SelectItem key={m.key} value={m.key}>
            {m.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

const modelKey = (m: SessionModel | null) => (m ? `${m.provider}/${m.model}` : DEFAULT);

function Defaults({
  value,
  onChange,
}: {
  value: ReviewDefaults;
  onChange: (next: ReviewDefaults) => void;
}) {
  const models = useModels();
  const set = (patch: Partial<ReviewDefaults>) => onChange({ ...value, ...patch });
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-1 font-medium">{t("reviewer.config.defaults")}</legend>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="review-model">{t("reviewer.config.model")}</Label>
        <ModelPick
          id="review-model"
          value={modelKey(value.model)}
          onChange={(key) => set({ model: models.find((m) => m.key === key)?.value ?? null })}
        />
        {!value.model && (
          <span className="text-xs text-ink-faint">{t("reviewer.config.defaultModel")}</span>
        )}
      </div>
      <div className="flex flex-wrap gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="review-gate">{t("reviewer.config.gate")}</Label>
          <Select value={value.gate} onValueChange={(v) => set({ gate: v as ReviewGate })}>
            <SelectTrigger id="review-gate" className="w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {GATES.map((g) => (
                <SelectItem key={g} value={g}>
                  {gateLabel(g)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="review-style">{t("reviewer.config.style")}</Label>
          <Select value={value.style} onValueChange={(v) => set({ style: v as ReviewStyle })}>
            <SelectTrigger id="review-style" className="w-40">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {STYLES.map((s) => (
                <SelectItem key={s} value={s}>
                  {styleLabel(s)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      </div>
      {(
        [
          ["use_review_md", t("reviewer.config.reviewMd")],
          ["skip_bot_prs", t("reviewer.config.skipBots")],
          ["resolve_fixed_threads", t("reviewer.config.resolveFixed")],
        ] as const
      ).map(([key, label]) => (
        <div key={key} className="flex items-center gap-2">
          <Switch
            id={`review-${key}`}
            checked={value[key]}
            onCheckedChange={(on) => set({ [key]: on })}
          />
          <Label htmlFor={`review-${key}`}>{label}</Label>
        </div>
      ))}
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="review-focus">{t("reviewer.config.focus")}</Label>
        <Input
          id="review-focus"
          placeholder={t("reviewer.config.focusHint")}
          defaultValue={value.focus_areas.join(", ")}
          onBlur={(e) => set({ focus_areas: lines(e.target.value) })}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="review-guidelines">{t("reviewer.config.guidelines")}</Label>
        <Textarea
          id="review-guidelines"
          rows={2}
          placeholder={t("reviewer.config.guidelinesHint")}
          defaultValue={value.guideline_repos.join("\n")}
          onBlur={(e) => set({ guideline_repos: lines(e.target.value) })}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="review-skipped">{t("reviewer.config.skipped")}</Label>
        <Textarea
          id="review-skipped"
          rows={2}
          placeholder={t("reviewer.config.skippedHint")}
          defaultValue={value.skipped_branches.join("\n")}
          onBlur={(e) => set({ skipped_branches: lines(e.target.value) })}
        />
      </div>
    </fieldset>
  );
}

/** How many settings an override changes. */
export const overridden = (o: ReviewOverride) =>
  (
    [
      "model",
      "gate",
      "style",
      "use_review_md",
      "guideline_repos",
      "skip_bot_prs",
      "resolve_fixed_threads",
      "focus_areas",
      "skipped_branches",
    ] as const
  ).filter((k) => o[k] !== null && o[k] !== undefined).length;

function OverrideCard({
  value,
  defaults,
  onChange,
  onRemove,
}: {
  value: ReviewOverride;
  defaults: ReviewDefaults;
  onChange: (next: ReviewOverride) => void;
  onRemove: () => void;
}) {
  const models = useModels();
  const set = (patch: Partial<ReviewOverride>) => onChange({ ...value, ...patch });
  const bool = (key: "use_review_md" | "skip_bot_prs" | "resolve_fixed_threads", label: string) => (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={`${value.repo}-${key}`} className="text-xs">
        {label}
      </Label>
      <Select
        value={value[key] === null || value[key] === undefined ? INHERIT : String(value[key])}
        onValueChange={(v) => set({ [key]: v === INHERIT ? null : v === "true" })}
      >
        <SelectTrigger id={`${value.repo}-${key}`} size="sm" className="w-52">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={INHERIT}>
            {t("reviewer.override.inherits", { value: onOff(defaults[key]) })}
          </SelectItem>
          <SelectItem value="true">{t("reviewer.override.on")}</SelectItem>
          <SelectItem value="false">{t("reviewer.override.off")}</SelectItem>
        </SelectContent>
      </Select>
    </div>
  );
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex items-center gap-2">
        <h4 className="flex-1 font-mono text-sm font-medium">{value.repo}</h4>
        <span className="text-xs text-ink-muted">
          {tn("reviewer.override.count", overridden(value))}
        </span>
        <Button size="sm" variant="ghost" className="gap-1.5" onClick={onRemove}>
          <Trash2 aria-hidden />
          {t("reviewer.override.remove")}
        </Button>
      </div>
      <div className="flex flex-wrap gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${value.repo}-model`} className="text-xs">
            {t("reviewer.config.model")}
          </Label>
          <ModelPick
            id={`${value.repo}-model`}
            value={
              value.model === undefined || value.model === null ? INHERIT : modelKey(value.model)
            }
            inherit={defaults.model ? defaults.model.model : t("reviewer.override.defaultModel")}
            onChange={(key) =>
              set({
                model: key === INHERIT ? null : (models.find((m) => m.key === key)?.value ?? null),
              })
            }
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${value.repo}-gate`} className="text-xs">
            {t("reviewer.config.gate")}
          </Label>
          <Select
            value={value.gate ?? INHERIT}
            onValueChange={(v) => set({ gate: v === INHERIT ? null : (v as ReviewGate) })}
          >
            <SelectTrigger id={`${value.repo}-gate`} size="sm" className="w-52">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={INHERIT}>
                {t("reviewer.override.inherits", { value: gateLabel(defaults.gate) })}
              </SelectItem>
              {GATES.map((g) => (
                <SelectItem key={g} value={g}>
                  {gateLabel(g)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${value.repo}-style`} className="text-xs">
            {t("reviewer.config.style")}
          </Label>
          <Select
            value={value.style ?? INHERIT}
            onValueChange={(v) => set({ style: v === INHERIT ? null : (v as ReviewStyle) })}
          >
            <SelectTrigger id={`${value.repo}-style`} size="sm" className="w-52">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={INHERIT}>
                {t("reviewer.override.inherits", { value: styleLabel(defaults.style) })}
              </SelectItem>
              {STYLES.map((s) => (
                <SelectItem key={s} value={s}>
                  {styleLabel(s)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        {bool("use_review_md", t("reviewer.config.reviewMd"))}
        {bool("skip_bot_prs", t("reviewer.config.skipBots"))}
        {bool("resolve_fixed_threads", t("reviewer.config.resolveFixed"))}
      </div>
      {(
        [
          ["focus_areas", t("reviewer.config.focus")],
          ["guideline_repos", t("reviewer.config.guidelines")],
          ["skipped_branches", t("reviewer.config.skipped")],
        ] as const
      ).map(([key, label]) => (
        <div key={key} className="flex flex-col gap-1.5">
          <Label htmlFor={`${value.repo}-${key}`} className="text-xs">
            {label}
          </Label>
          <div className="flex gap-2">
            <Input
              id={`${value.repo}-${key}`}
              placeholder={t("reviewer.override.inherits", {
                value: defaults[key].join(", ") || t("reviewer.override.none"),
              })}
              defaultValue={value[key]?.join(", ") ?? ""}
              onBlur={(e) => set({ [key]: e.target.value.trim() ? lines(e.target.value) : null })}
              className="h-8"
            />
          </div>
          <span className="text-xs text-ink-faint">{t("reviewer.override.listHint")}</span>
        </div>
      ))}
    </li>
  );
}

const onOff = (b: boolean) => (b ? t("reviewer.override.on") : t("reviewer.override.off"));

const blankOverride = (repo: string): ReviewOverride => ({
  repo,
  model: null,
  gate: null,
  style: null,
  use_review_md: null,
  guideline_repos: null,
  skip_bot_prs: null,
  resolve_fixed_threads: null,
  focus_areas: null,
  skipped_branches: null,
});

function Form({ initial }: { initial: ReviewerConfig }) {
  const { save } = useConfig();
  const repos = useRepos();
  const [config, setConfig] = useState(initial);
  const [filter, setFilter] = useState("");
  const [newRepo, setNewRepo] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const set = (patch: Partial<ReviewerConfig>) => setConfig((c) => ({ ...c, ...patch }));
  const listed = (repos.data?.repos ?? []).filter((r) =>
    r.full_name.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (config.scope === "selected" && config.repos.length === 0)
      return setProblem(t("reviewer.config.needRepo"));
    const bad = [...config.defaults.guideline_repos].find((r) => !isRepoName(r));
    if (bad) return setProblem(t("reviewer.config.badRepo", { name: bad }));
    setProblem(null);
    save.mutate(config);
  };
  return (
    <form
      onSubmit={submit}
      aria-label={t("reviewer.config.title")}
      className="flex max-w-3xl flex-col gap-6 p-4"
    >
      <p className="text-sm text-ink-muted">{t("reviewer.config.about")}</p>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="review-provider">{t("reviewer.config.provider")}</Label>
        <Select
          value={config.provider}
          onValueChange={(v) => set({ provider: v as ReviewerConfig["provider"] })}
        >
          <SelectTrigger id="review-provider" className="w-48">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="github">{t("reviewer.config.github")}</SelectItem>
            <SelectItem value="gitlab">{t("reviewer.config.gitlab")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div className="flex items-center gap-2">
        <Switch
          id="review-enabled"
          checked={config.enabled}
          onCheckedChange={(on) => set({ enabled: on })}
        />
        <Label htmlFor="review-enabled">{t("reviewer.config.enabled")}</Label>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 font-medium">{t("reviewer.config.repositories")}</legend>
        <RadioGroup
          value={config.scope}
          onValueChange={(v) => set({ scope: v as ReviewerConfig["scope"] })}
        >
          <div className="flex items-center gap-2">
            <RadioGroupItem id="review-all" value="all" />
            <Label htmlFor="review-all" className="font-normal">
              {t("reviewer.config.all")}
            </Label>
          </div>
          <div className="flex items-center gap-2">
            <RadioGroupItem id="review-selected" value="selected" />
            <Label htmlFor="review-selected" className="font-normal">
              {t("reviewer.config.selected")}
            </Label>
          </div>
        </RadioGroup>
        {config.scope === "selected" &&
          (repos.data && !repos.data.connected ? (
            <p className="text-sm text-ink-muted">
              {config.provider === "gitlab"
                ? t("reviewer.config.connectGitlab")
                : t("reviewer.config.connect")}
            </p>
          ) : repos.data?.error ? (
            <p className="text-sm text-fault">
              {t("reviewer.config.reposFailed", { why: repos.data.error })}
            </p>
          ) : (
            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <Input
                  type="search"
                  aria-label={t("reviewer.config.filter")}
                  placeholder={t("reviewer.config.filter")}
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  className="h-8 w-64"
                />
                <span className="text-xs text-ink-muted">
                  {t("reviewer.config.selectedCount", { count: String(config.repos.length) })}
                </span>
              </div>
              <ul className="flex max-h-64 flex-col gap-1 overflow-auto rounded-md border border-line p-2">
                {listed.length === 0 && (
                  <li className="text-sm text-ink-muted">{t("reviewer.config.noRepos")}</li>
                )}
                {listed.map((r) => (
                  <li key={r.full_name} className="flex items-center gap-2">
                    <Checkbox
                      id={`repo-${r.full_name}`}
                      checked={config.repos.includes(r.full_name)}
                      onCheckedChange={(on) =>
                        set({
                          repos: on
                            ? [...config.repos, r.full_name]
                            : config.repos.filter((x) => x !== r.full_name),
                        })
                      }
                    />
                    <Label
                      htmlFor={`repo-${r.full_name}`}
                      className="font-mono text-sm font-normal"
                    >
                      {r.full_name}
                    </Label>
                    {r.private && (
                      <span className="text-xs text-ink-faint">{t("reviewer.config.private")}</span>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          ))}
      </fieldset>
      <Defaults value={config.defaults} onChange={(defaults) => set({ defaults })} />
      <section aria-label={t("reviewer.override.title")} className="flex flex-col gap-3">
        <h3 className="font-medium">{t("reviewer.override.title")}</h3>
        <p className="text-sm text-ink-muted">{t("reviewer.override.about")}</p>
        <ul className="flex flex-col gap-3">
          {config.overrides.map((o) => (
            <OverrideCard
              key={o.repo}
              value={o}
              defaults={config.defaults}
              onChange={(next) =>
                set({ overrides: config.overrides.map((x) => (x.repo === o.repo ? next : x)) })
              }
              onRemove={() => set({ overrides: config.overrides.filter((x) => x.repo !== o.repo) })}
            />
          ))}
        </ul>
        <div className="flex gap-2">
          <Input
            aria-label={t("reviewer.override.repo")}
            placeholder={t("reviewer.override.repo")}
            value={newRepo}
            onChange={(e) => setNewRepo(e.target.value)}
            className="h-8 w-64 font-mono"
          />
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="gap-1.5"
            onClick={() => {
              const repo = newRepo.trim();
              if (!isRepoName(repo))
                return setProblem(t("reviewer.config.badRepo", { name: repo }));
              if (config.overrides.some((o) => o.repo === repo))
                return setProblem(t("reviewer.override.already", { name: repo }));
              setProblem(null);
              set({ overrides: [...config.overrides, blankOverride(repo)] });
              setNewRepo("");
            }}
          >
            <Plus aria-hidden />
            {t("reviewer.override.add")}
          </Button>
        </div>
      </section>
      {problem && (
        <p role="alert" className="text-sm text-fault">
          {problem}
        </p>
      )}
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {save.isPending ? t("reviewer.config.saving") : t("reviewer.config.save")}
        </Button>
        {save.isSuccess && (
          <span role="status" className="text-sm text-done">
            {t("reviewer.config.saved")}
          </span>
        )}
      </div>
    </form>
  );
}

/** Reviewer's configuration: provider, toggle, repositories, defaults and per-repository overrides. */
export function Config() {
  const { config } = useConfig();
  if (!config.data)
    return <p className="p-4 text-sm text-ink-muted">{t("reviewer.detail.reading")}</p>;
  return <Form initial={config.data} />;
}
