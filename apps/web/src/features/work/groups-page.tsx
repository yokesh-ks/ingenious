import { ArrowRightLeft, Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { Textarea } from "@/components/ui/textarea";
import { number, t } from "@/i18n";
import type { WorkCycle, WorkInitiative, WorkItemLink, WorkModule, WorkRelease } from "@/protocol";
import { useGroups } from "./api";
import { numberLabel, parseNumber, stateLabel } from "./labels";

type Kind = "cycles" | "modules" | "initiatives" | "releases";

/** The shape every group card needs, whatever kind it is. */
type Card = {
  id: string;
  name: string;
  meta: string | null;
  notes: string | null;
  items: WorkItemLink[];
  done: number;
  total: number;
};

function cardsOf(kind: Kind, data: unknown[]): Card[] {
  switch (kind) {
    case "cycles":
      return (data as Array<WorkCycle>).map((c) => ({
        id: c.id,
        name: c.name,
        meta: t("work.milestones.dates", { start: c.start_date, end: c.end_date }),
        notes: null,
        items: c.items,
        done: c.done,
        total: c.items.length,
      }));
    case "modules":
      return (data as Array<WorkModule>).map((m) => ({
        id: m.id,
        name: m.name,
        meta: m.description || null,
        notes: null,
        items: m.items,
        done: m.done,
        total: m.items.length,
      }));
    case "initiatives":
      return (data as Array<WorkInitiative>).map((i) => ({
        id: i.id,
        name: i.name,
        meta: i.target_date
          ? i.description
            ? t("work.plans.targetAndDescription", {
                date: i.target_date,
                description: i.description,
              })
            : t("work.plans.target", { date: i.target_date })
          : i.description || null,
        notes: null,
        items: i.epics.map((e) => e.item),
        done: i.done,
        total: i.total,
      }));
    case "releases":
      return (data as Array<WorkRelease>).map((r) => ({
        id: r.id,
        name: r.name,
        meta: r.target_date
          ? t("work.plans.target", { date: r.target_date })
          : r.description || null,
        notes: r.notes || null,
        items: r.items,
        done: r.done,
        total: r.items.length,
      }));
  }
}

function GroupCard({ kind, card, others }: { kind: Kind; card: Card; others: Card[] }) {
  const groups = useGroups(kind);
  const [text, setText] = useState("");
  const [error, setError] = useState(false);
  const add = (event: React.FormEvent) => {
    event.preventDefault();
    const n = parseNumber(text);
    setError(n === null);
    if (n !== null)
      groups.addItem.mutate({ id: card.id, number: n }, { onSuccess: () => setText("") });
  };
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <div className="flex items-start gap-2">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <h3 className="font-medium">{card.name}</h3>
          {card.meta && <p className="text-xs text-ink-muted">{card.meta}</p>}
        </div>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t("work.milestones.delete", { name: card.name })}
          onClick={() => groups.remove.mutate(card.id)}
        >
          <Trash2 />
        </Button>
      </div>
      <div className="flex items-center gap-2">
        <Progress
          value={card.total ? (card.done / card.total) * 100 : 0}
          className="h-1.5 flex-1"
        />
        <span className="text-xs text-ink-muted tabular-nums">
          {t("work.relation.progress", { done: number(card.done), total: number(card.total) })}
        </span>
      </div>
      {card.items.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {kind === "initiatives" ? t("work.plans.noEpics") : t("work.milestones.noItems")}
        </p>
      ) : (
        <ul aria-label={card.name} className="flex flex-col gap-1">
          {card.items.map((item) => (
            <li key={item.id} className="flex items-center gap-2 text-sm">
              <span className="text-ink-muted tabular-nums">{numberLabel(item.number)}</span>
              <span className="flex-1 truncate">{item.title}</span>
              <span className="text-xs text-ink-faint">{stateLabel(item.state)}</span>
              {others.length > 0 && (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      size="icon-xs"
                      variant="ghost"
                      aria-label={t("work.board.moveItem", { number: String(item.number) })}
                    >
                      <ArrowRightLeft />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuLabel>
                      {t("work.board.moveItem", { number: String(item.number) })}
                    </DropdownMenuLabel>
                    {others.map((other) => (
                      <DropdownMenuItem
                        key={other.id}
                        onSelect={() =>
                          groups.moveItem.mutate({
                            from: card.id,
                            to: other.id,
                            item: item.id,
                            number: Number(item.number),
                          })
                        }
                      >
                        {other.name}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label={t("work.milestones.removeItem", { number: String(item.number) })}
                onClick={() => groups.removeItem.mutate({ id: card.id, item: item.id })}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      {card.notes && (
        <details className="text-sm">
          <summary className="cursor-pointer text-ink-muted">{t("work.plans.notes")}</summary>
          <pre className="mt-2 font-sans whitespace-pre-wrap">{card.notes}</pre>
        </details>
      )}
      <form onSubmit={add} className="flex gap-2">
        <Input
          aria-label={t("work.relation.otherNumber")}
          placeholder={t("work.relation.otherNumber")}
          aria-invalid={error || undefined}
          value={text}
          onChange={(e) => setText(e.target.value)}
          className="h-8"
        />
        <Button size="sm" variant="outline" type="submit">
          {kind === "initiatives" ? t("work.plans.addEpic") : t("work.milestones.addItem")}
        </Button>
      </form>
      {error && (
        <p role="alert" className="text-sm text-fault">
          {t("work.relation.numberInvalid")}
        </p>
      )}
    </li>
  );
}

type Words = {
  title: string;
  add: string;
  newOne: string;
  none: string;
  dated: "range" | "target" | null;
};

function copyOf(kind: Kind): Words {
  switch (kind) {
    case "cycles":
      return {
        title: t("work.milestones.cycles"),
        add: t("work.milestones.addCycle"),
        newOne: t("work.milestones.newCycle"),
        none: t("work.milestones.noCycles"),
        dated: "range",
      };
    case "modules":
      return {
        title: t("work.milestones.modules"),
        add: t("work.milestones.addModule"),
        newOne: t("work.milestones.newModule"),
        none: t("work.milestones.noModules"),
        dated: null,
      };
    case "initiatives":
      return {
        title: t("work.sidebar.initiatives"),
        add: t("work.plans.addInitiative"),
        newOne: t("work.plans.newInitiative"),
        none: t("work.plans.noInitiatives"),
        dated: "target",
      };
    case "releases":
      return {
        title: t("work.sidebar.releases"),
        add: t("work.plans.addRelease"),
        newOne: t("work.plans.newRelease"),
        none: t("work.plans.noReleases"),
        dated: "target",
      };
  }
}

function CreateForm({ kind }: { kind: Kind }) {
  const groups = useGroups(kind);
  const words = copyOf(kind);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    const body: Record<string, string | null> =
      words.dated === "range"
        ? { name: name.trim(), start_date: start, end_date: end }
        : words.dated === "target"
          ? { name: name.trim(), description, target_date: start || null }
          : { name: name.trim(), description };
    groups.create.mutate(body, {
      onSuccess: () => {
        setName("");
        setDescription("");
        setStart("");
        setEnd("");
      },
    });
  };
  return (
    <form onSubmit={submit} aria-label={words.newOne} className="flex flex-wrap items-end gap-2">
      <Input
        aria-label={t("work.milestones.name")}
        placeholder={words.newOne}
        value={name}
        onChange={(e) => setName(e.target.value)}
        className="h-8 w-56"
      />
      {words.dated === "range" ? (
        <>
          <Input
            type="date"
            aria-label={t("work.milestones.start")}
            value={start}
            onChange={(e) => setStart(e.target.value)}
            className="h-8 w-40"
            required
          />
          <Input
            type="date"
            aria-label={t("work.milestones.end")}
            value={end}
            onChange={(e) => setEnd(e.target.value)}
            className="h-8 w-40"
            required
          />
        </>
      ) : (
        <>
          {words.dated === "target" && (
            <Input
              type="date"
              aria-label={
                kind === "releases" ? t("work.plans.shipDate") : t("work.plans.targetDate")
              }
              value={start}
              onChange={(e) => setStart(e.target.value)}
              className="h-8 w-40"
            />
          )}
          <Textarea
            aria-label={t("work.milestones.description")}
            placeholder={t("work.milestones.description")}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            rows={1}
            className="min-h-8 w-64"
          />
        </>
      )}
      <Button size="sm" type="submit" className="gap-1.5" disabled={!name.trim()}>
        <Plus aria-hidden />
        {words.add}
      </Button>
    </form>
  );
}

function GroupList({ kind }: { kind: Kind }) {
  const groups = useGroups(kind);
  const words = copyOf(kind);
  const cards = cardsOf(kind, groups.list.data ?? []);
  return (
    <section aria-label={words.title} className="flex flex-col gap-3">
      <h2 className="text-lg font-medium">{words.title}</h2>
      <CreateForm kind={kind} />
      {groups.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("work.milestones.reading")}
        </p>
      ) : cards.length === 0 ? (
        <p className="text-sm text-ink-muted">{words.none}</p>
      ) : (
        <ul className="grid gap-3 xl:grid-cols-2">
          {cards.map((card) => (
            <GroupCard
              key={card.id}
              kind={kind}
              card={card}
              others={cards.filter((c) => c.id !== card.id)}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

/** Cycles and modules, each with its items, which move between them. */
export function MilestonesPage() {
  return (
    <div className="flex flex-col gap-8 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">{t("work.milestones.intro")}</p>
      <GroupList kind="cycles" />
      <GroupList kind="modules" />
    </div>
  );
}

/** Initiatives or releases: plans that group items toward a goal or a version. */
export function PlansPage({ kind }: { kind: "initiatives" | "releases" }) {
  return (
    <div className="flex flex-col gap-4 p-4">
      <p className="max-w-2xl text-sm text-ink-muted">
        {kind === "initiatives" ? t("work.plans.initiativesIntro") : t("work.plans.releasesIntro")}
      </p>
      <GroupList kind={kind} />
    </div>
  );
}
