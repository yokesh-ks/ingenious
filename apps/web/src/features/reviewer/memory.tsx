import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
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
import { relative, t, tn } from "@/i18n";
import type {
  ReviewMemory,
  ReviewMemoryKind,
  ReviewMemorySettings,
  ReviewMemorySource,
} from "@/protocol";
import { type MemoryFilters, useMemory, useMemorySettings } from "./api";
import { MEMORY_KINDS, MEMORY_SOURCES, memoryKindLabel, memorySourceLabel } from "./labels";

const ANY = "__any__";

function Settings() {
  const { settings, save, sync } = useMemorySettings();
  const [draft, setDraft] = useState<ReviewMemorySettings | null>(null);
  const value = draft ?? settings.data;
  if (!value) return null;
  const set = (patch: Partial<ReviewMemorySettings>) => setDraft({ ...value, ...patch });
  const result = sync.data;
  return (
    <section
      aria-label={t("reviewer.memory.saveSettings")}
      className="flex flex-col gap-3 rounded-lg border border-line p-4"
    >
      {(
        [
          [
            "use_in_reviews",
            t("reviewer.memory.useInReviews"),
            t("reviewer.memory.useInReviewsAbout"),
          ],
          [
            "capture_threads",
            t("reviewer.memory.captureThreads"),
            t("reviewer.memory.captureThreadsAbout"),
          ],
          [
            "import_review_md",
            t("reviewer.memory.importReviewMd"),
            t("reviewer.memory.importReviewMdAbout"),
          ],
        ] as const
      ).map(([key, label, about]) => (
        <div key={key} className="flex items-start gap-2">
          <Switch
            id={`memory-${key}`}
            checked={value[key]}
            onCheckedChange={(on) => set({ [key]: on })}
          />
          <Label htmlFor={`memory-${key}`} className="flex flex-col items-start gap-0.5">
            {label}
            <span className="text-xs font-normal text-ink-muted">{about}</span>
          </Label>
        </div>
      ))}
      <div className="flex flex-wrap gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="memory-days" className="text-xs">
            {t("reviewer.memory.retentionDays")}
          </Label>
          <Input
            id="memory-days"
            type="number"
            min={0}
            value={value.retention_days}
            onChange={(e) => set({ retention_days: Number(e.target.value) })}
            className="w-28"
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="memory-max" className="text-xs">
            {t("reviewer.memory.maxEntries")}
          </Label>
          <Input
            id="memory-max"
            type="number"
            min={1}
            value={value.max_entries}
            onChange={(e) => set({ max_entries: Number(e.target.value) })}
            className="w-28"
          />
        </div>
      </div>
      <p className="text-xs text-ink-faint">{t("reviewer.memory.retentionAbout")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          size="sm"
          disabled={!draft}
          onClick={() => draft && save.mutate(draft, { onSuccess: () => setDraft(null) })}
        >
          {t("reviewer.memory.saveSettings")}
        </Button>
        <Button size="sm" variant="outline" disabled={sync.isPending} onClick={() => sync.mutate()}>
          {sync.isPending ? t("reviewer.memory.sync.running") : t("reviewer.memory.sync.now")}
        </Button>
        {save.isSuccess && (
          <span className="text-sm text-done">{t("reviewer.memory.settingsSaved")}</span>
        )}
      </div>
      {result && (
        <div className="flex flex-col gap-1 text-sm">
          <h3 className="font-medium">{t("reviewer.memory.sync.title")}</h3>
          {result.imports.length === 0 ? (
            <p className="text-ink-muted">{t("reviewer.memory.sync.noImports")}</p>
          ) : (
            <ul className="flex flex-col gap-0.5">
              {result.imports.map((i) => (
                <li key={i.repo} className="flex gap-2">
                  <span className="font-mono">{i.repo}</span>
                  <span className="text-ink-muted">
                    {t("reviewer.memory.sync.withEntries", {
                      state: t(
                        `reviewer.memory.sync.${i.state === "imported" ? "imported" : i.state === "unchanged" ? "unchanged" : i.state === "missing" ? "missing" : "failed"}`,
                      ),
                      entries: tn("reviewer.memory.sync.entries", i.entries),
                    })}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </section>
  );
}

function EntryForm({
  editing,
  onSave,
  onCancel,
}: {
  editing: ReviewMemory | null;
  onSave: (body: { repo: string | null; kind: ReviewMemoryKind; content: string }) => void;
  onCancel?: () => void;
}) {
  const [repo, setRepo] = useState(editing?.repo ?? "");
  const [kind, setKind] = useState<ReviewMemoryKind>(editing?.kind ?? "convention");
  const [content, setContent] = useState(editing?.content ?? "");
  return (
    <form
      aria-label={editing ? t("reviewer.memory.edit") : t("reviewer.memory.add")}
      className="flex flex-col gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!content.trim()) return;
        onSave({ repo: repo.trim() || null, kind, content: content.trim() });
        if (!editing) setContent("");
      }}
    >
      <Textarea
        aria-label={t("reviewer.memory.content")}
        placeholder={t("reviewer.memory.content")}
        value={content}
        onChange={(e) => setContent(e.target.value)}
      />
      <div className="flex flex-wrap gap-2">
        <Input
          aria-label={t("reviewer.memory.scope")}
          placeholder={t("reviewer.memory.everyRepo")}
          value={repo}
          onChange={(e) => setRepo(e.target.value)}
          className="h-8 w-56 font-mono"
        />
        <Select value={kind} onValueChange={(v) => setKind(v as ReviewMemoryKind)}>
          <SelectTrigger size="sm" aria-label={t("reviewer.memory.kind")} className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {MEMORY_KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {memoryKindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Button size="sm" type="submit" disabled={!content.trim()}>
          {editing ? t("reviewer.memory.save") : t("reviewer.memory.addButton")}
        </Button>
        {onCancel && (
          <Button size="sm" type="button" variant="ghost" onClick={onCancel}>
            {t("work.panel.cancel")}
          </Button>
        )}
      </div>
    </form>
  );
}

/** What reviews keep in mind: entries by type and source, filters, settings and sync. */
export function Memory() {
  const [filters, setFilters] = useState<MemoryFilters>({
    scope: null,
    kind: null,
    source: null,
    query: "",
  });
  const memory = useMemory(filters);
  const [editing, setEditing] = useState<string | null>(null);
  const [cleared, setCleared] = useState<number | null>(null);
  const list = memory.list.data ?? [];
  const filtered =
    filters.scope !== null ||
    filters.kind !== null ||
    filters.source !== null ||
    filters.query.trim() !== "";
  return (
    <div className="flex max-w-4xl flex-col gap-4 p-4">
      <Settings />
      <section className="flex flex-col gap-2 rounded-lg border border-line p-4">
        <h3 className="text-sm font-medium">{t("reviewer.memory.add")}</h3>
        <EntryForm editing={null} onSave={(body) => memory.add.mutate(body)} />
      </section>
      <div
        role="toolbar"
        aria-label={t("reviewer.memory.title")}
        className="flex flex-wrap items-center gap-2"
      >
        <Input
          type="search"
          aria-label={t("reviewer.memory.search")}
          placeholder={t("reviewer.memory.search")}
          value={filters.query}
          onChange={(e) => setFilters({ ...filters, query: e.target.value })}
          className="h-8 w-56"
        />
        <Input
          aria-label={t("reviewer.memory.scope")}
          placeholder={t("reviewer.memory.allScopes")}
          value={filters.scope ?? ""}
          onChange={(e) => setFilters({ ...filters, scope: e.target.value.trim() || null })}
          className="h-8 w-48 font-mono"
        />
        <Select
          value={filters.kind ?? ANY}
          onValueChange={(v) =>
            setFilters({ ...filters, kind: v === ANY ? null : (v as ReviewMemoryKind) })
          }
        >
          <SelectTrigger size="sm" aria-label={t("reviewer.memory.kind")} className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ANY}>{t("reviewer.memory.allKinds")}</SelectItem>
            {MEMORY_KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {memoryKindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Select
          value={filters.source ?? ANY}
          onValueChange={(v) =>
            setFilters({ ...filters, source: v === ANY ? null : (v as ReviewMemorySource) })
          }
        >
          <SelectTrigger size="sm" aria-label={t("reviewer.memory.source")} className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ANY}>{t("reviewer.memory.allSources")}</SelectItem>
            {MEMORY_SOURCES.map((s) => (
              <SelectItem key={s} value={s}>
                {memorySourceLabel(s)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {list.length > 0 && (
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto text-fault"
            onClick={() => {
              if (window.confirm(t("reviewer.memory.clearConfirm")))
                memory.clear.mutate(undefined, { onSuccess: (r) => setCleared(Number(r.removed)) });
            }}
          >
            {filtered
              ? tn("reviewer.memory.clearMatching", list.length)
              : tn("reviewer.memory.clearAll", list.length)}
          </Button>
        )}
      </div>
      {cleared !== null && (
        <p role="status" className="text-sm text-done">
          {tn("reviewer.memory.cleared", cleared)}
        </p>
      )}
      {memory.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("reviewer.memory.reading")}
        </p>
      ) : list.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {filtered ? t("reviewer.memory.noMatch") : t("reviewer.memory.none")}
        </p>
      ) : (
        <ul aria-label={t("reviewer.memory.title")} className="flex flex-col gap-2">
          {list.map((entry) => (
            <li key={entry.id} className="flex flex-col gap-2 rounded-md border border-line p-3">
              {editing === entry.id ? (
                <EntryForm
                  editing={entry}
                  onSave={(body) =>
                    memory.save.mutate(
                      { id: entry.id, ...body },
                      { onSuccess: () => setEditing(null) },
                    )
                  }
                  onCancel={() => setEditing(null)}
                />
              ) : (
                <>
                  <p className="text-sm whitespace-pre-wrap">{entry.content}</p>
                  <div className="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                    <Badge variant="secondary">{memoryKindLabel(entry.kind)}</Badge>
                    <Badge variant="outline">{memorySourceLabel(entry.source)}</Badge>
                    <span className="font-mono">
                      {entry.repo ?? t("reviewer.memory.everyRepo")}
                    </span>
                    <span>
                      {t("reviewer.memory.updated", { when: relative(Number(entry.updated_at)) })}
                    </span>
                    <span className="ml-auto flex gap-1">
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={t("reviewer.memory.edit")}
                        onClick={() => setEditing(entry.id)}
                      >
                        <Pencil />
                      </Button>
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={t("reviewer.memory.delete")}
                        onClick={() => memory.remove.mutate(entry.id)}
                      >
                        <Trash2 />
                      </Button>
                    </span>
                  </div>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
