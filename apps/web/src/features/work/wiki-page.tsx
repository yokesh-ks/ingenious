import { FilePlus, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { Markdown } from "@/components/markdown/markdown";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { WikiPage } from "@/protocol";
import { useWikiPages } from "./api-more";
import { numberLabel, stateLabel } from "./labels";

type Node = { page: WikiPage; depth: number };

/** The pages in tree order, each with its depth under the top level. */
export function flattenPages(pages: readonly WikiPage[]): Node[] {
  const children = new Map<string | null, WikiPage[]>();
  for (const page of pages) {
    const parent = pages.some((p) => p.id === page.parent_id) ? page.parent_id : null;
    children.set(parent, [...(children.get(parent) ?? []), page]);
  }
  const out: Node[] = [];
  const walk = (parent: string | null, depth: number) => {
    for (const page of (children.get(parent) ?? []).toSorted((a, b) =>
      a.title.localeCompare(b.title),
    )) {
      out.push({ page, depth });
      walk(page.id, depth + 1);
    }
  };
  walk(null, 0);
  return out;
}

const TOP = "__top__";

function Editor({ page, nodes }: { page: WikiPage; nodes: Node[] }) {
  const wiki = useWikiPages();
  const [title, setTitle] = useState(page.title);
  const [body, setBody] = useState(page.body);
  const [parent, setParent] = useState(page.parent_id ?? TOP);
  // A page cannot sit under itself or one of its own sub-pages.
  const below = useMemo(() => {
    const out = new Set([page.id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const { page: p } of nodes) {
        if (p.parent_id && out.has(p.parent_id) && !out.has(p.id)) {
          out.add(p.id);
          grew = true;
        }
      }
    }
    return out;
  }, [nodes, page.id]);
  const changed = title !== page.title || body !== page.body || parent !== (page.parent_id ?? TOP);
  const save = () =>
    wiki.save.mutate({
      id: page.id,
      body: { title, body, parent_id: parent === TOP ? null : parent },
    });
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-3 p-4">
      <div className="flex items-end gap-2">
        <div className="flex flex-1 flex-col gap-1.5">
          <Label htmlFor="wiki-title" className="text-xs text-ink-muted">
            {t("wiki.title")}
          </Label>
          <Input id="wiki-title" value={title} onChange={(e) => setTitle(e.target.value)} />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="wiki-parent" className="text-xs text-ink-muted">
            {t("wiki.parent")}
          </Label>
          <Select value={parent} onValueChange={setParent}>
            <SelectTrigger id="wiki-parent" className="w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={TOP}>{t("wiki.top")}</SelectItem>
              {nodes
                .filter((n) => !below.has(n.page.id))
                .map((n) => (
                  <SelectItem key={n.page.id} value={n.page.id}>
                    {n.page.title || t("wiki.untitled")}
                  </SelectItem>
                ))}
            </SelectContent>
          </Select>
        </div>
        <Button onClick={save} disabled={!changed || wiki.save.isPending}>
          {t("wiki.save")}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          aria-label={t("wiki.delete")}
          onClick={() => window.confirm(t("wiki.deleteAsk")) && wiki.remove.mutate(page.id)}
        >
          <Trash2 />
        </Button>
      </div>
      <Tabs defaultValue="edit" className="flex min-h-0 flex-1 flex-col">
        <TabsList>
          <TabsTrigger value="edit">{t("wiki.body")}</TabsTrigger>
          <TabsTrigger value="preview">{t("wiki.preview")}</TabsTrigger>
        </TabsList>
        <TabsContent value="edit" className="flex flex-col gap-1.5">
          <Textarea
            aria-label={t("wiki.body")}
            aria-describedby="wiki-body-hint"
            value={body}
            onChange={(e) => setBody(e.target.value)}
            className="min-h-80 font-mono text-sm"
          />
          <span id="wiki-body-hint" className="text-xs text-ink-faint">
            {t("wiki.bodyHint")}
          </span>
        </TabsContent>
        <TabsContent value="preview" className="prose-sm max-w-none text-sm">
          <Markdown text={body} />
        </TabsContent>
      </Tabs>
      <section
        aria-label={t("wiki.mentions")}
        className="flex flex-col gap-1.5 border-t border-line pt-3"
      >
        <h3 className="text-sm font-medium">{t("wiki.mentions")}</h3>
        {page.mentions.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("wiki.noMentions")}</p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {page.mentions.map((m) => (
              <li key={m.id} className="flex gap-2">
                <span className="text-ink-muted">{numberLabel(m.number)}</span>
                <span className="flex-1 truncate">{m.title}</span>
                <span className="text-xs text-ink-faint">{stateLabel(m.state)}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/** Nested Markdown pages that can name work items. */
export function WikiPageView() {
  const wiki = useWikiPages();
  const [selected, setSelected] = useState<string | null>(null);
  const pages = wiki.list.data;
  const nodes = useMemo(() => flattenPages(pages ?? []), [pages]);
  const page = pages?.find((p) => p.id === selected) ?? null;
  const create = (parent: string | null) =>
    wiki.create.mutate(
      { title: t("wiki.untitled"), parent_id: parent, body: "" },
      { onSuccess: (made) => setSelected((made as WikiPage).id) },
    );
  return (
    <div className="flex min-h-0 flex-1">
      <nav
        aria-label={t("wiki.pages")}
        className="flex w-64 shrink-0 flex-col gap-1 border-r border-line p-3"
      >
        <div className="flex gap-1">
          <Button
            size="sm"
            variant="outline"
            className="flex-1 gap-1.5"
            onClick={() => create(null)}
          >
            <FilePlus aria-hidden />
            {t("wiki.newPage")}
          </Button>
          {page && (
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t("wiki.newSubPage")}
              onClick={() => create(page.id)}
            >
              <FilePlus />
            </Button>
          )}
        </div>
        {wiki.list.isPending ? (
          <p role="status" className="p-2 text-sm text-ink-muted">
            {t("wiki.reading")}
          </p>
        ) : nodes.length === 0 ? (
          <p className="p-2 text-sm text-ink-muted">{t("wiki.empty")}</p>
        ) : (
          <ul className="flex flex-col">
            {nodes.map(({ page: p, depth }) => (
              <li key={p.id}>
                <button
                  type="button"
                  aria-current={p.id === selected ? "page" : undefined}
                  onClick={() => setSelected(p.id)}
                  style={{ paddingLeft: `${0.5 + depth * 0.875}rem` }}
                  className={cn(
                    "w-full truncate rounded-md py-1 pr-2 text-left text-sm hover:bg-surface-raised",
                    p.id === selected && "bg-surface-raised font-medium",
                  )}
                >
                  {p.title || t("wiki.untitled")}
                </button>
              </li>
            ))}
          </ul>
        )}
      </nav>
      {page ? (
        <Editor key={`${page.id}:${page.updated_at}`} page={page} nodes={nodes} />
      ) : (
        <p className="grid flex-1 place-items-center text-sm text-ink-muted">{t("wiki.pick")}</p>
      )}
    </div>
  );
}
