import { useNavigate } from "@tanstack/react-router";
import {
  FolderInput,
  FolderPlus,
  LayoutGrid,
  List,
  MessageSquare,
  Pencil,
  Plus,
  Share2,
  Trash2,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useHost } from "@/host";
import { relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import { usePlatform } from "@/platform";
import type { Artifact, ArtifactKind, ShareRole } from "@/protocol";
import { threadsOf, useArtifacts, useComments, useFolders, useShare } from "./api";

const KINDS: ArtifactKind[] = [
  "doc",
  "slides",
  "sheet",
  "design",
  "dashboard",
  "whiteboard",
  "other",
];
const TEMPLATES: Exclude<ArtifactKind, "other">[] = [
  "doc",
  "slides",
  "sheet",
  "dashboard",
  "design",
  "whiteboard",
];
const ROLES: ShareRole[] = ["viewer", "commenter", "editor"];
const ALL = "__all__";

export function kindLabel(kind: ArtifactKind): string {
  switch (kind) {
    case "doc":
      return t("artifacts.kind.doc");
    case "slides":
      return t("artifacts.kind.slides");
    case "sheet":
      return t("artifacts.kind.sheet");
    case "design":
      return t("artifacts.kind.design");
    case "dashboard":
      return t("artifacts.kind.dashboard");
    case "whiteboard":
      return t("artifacts.kind.whiteboard");
    case "other":
      return t("artifacts.kind.other");
  }
}

function untitled(kind: Exclude<ArtifactKind, "other">): string {
  switch (kind) {
    case "doc":
      return t("artifacts.new.untitled.doc");
    case "slides":
      return t("artifacts.new.untitled.slides");
    case "sheet":
      return t("artifacts.new.untitled.sheet");
    case "design":
      return t("artifacts.new.untitled.design");
    case "dashboard":
      return t("artifacts.new.untitled.dashboard");
    case "whiteboard":
      return t("artifacts.new.untitled.whiteboard");
  }
}

function roleLabel(role: ShareRole): string {
  switch (role) {
    case "viewer":
      return t("artifacts.share.role.viewer");
    case "commenter":
      return t("artifacts.share.role.commenter");
    case "editor":
      return t("artifacts.share.role.editor");
  }
}

type Sort = "updated" | "opened" | "title";
type Owner = "all" | "mine" | "shared";

/** The artifacts that pass the search, type, owner and folder filters, in the chosen order. */
export function visibleArtifacts(
  list: readonly Artifact[],
  filters: { query: string; kind: string; owner: Owner; folder: string | null; sort: Sort },
): Artifact[] {
  const q = filters.query.trim().toLowerCase();
  return list
    .filter(
      (a) =>
        (!q || a.title.toLowerCase().includes(q)) &&
        (filters.kind === ALL || a.kind === filters.kind) &&
        (filters.owner === "all" || (filters.owner === "mine" ? a.owned : !a.owned)) &&
        (filters.folder === null || a.folder_id === filters.folder),
    )
    .toSorted((a, b) =>
      filters.sort === "title"
        ? a.title.localeCompare(b.title)
        : filters.sort === "opened"
          ? (b.opened_at ?? 0) - (a.opened_at ?? 0)
          : b.updated_at - a.updated_at,
    );
}

function NewArtifact({ folder }: { folder: string | null }) {
  const artifacts = useArtifacts();
  const navigate = useNavigate();
  const [kind, setKind] = useState<Exclude<ArtifactKind, "other"> | null>(null);
  const [title, setTitle] = useState("");
  const [brief, setBrief] = useState("");
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="sm" className="gap-1.5">
            <Plus aria-hidden />
            {t("artifacts.new.button")}
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {TEMPLATES.map((k) => (
            <DropdownMenuItem
              key={k}
              onSelect={() => {
                setKind(k);
                setTitle(untitled(k));
                setBrief("");
              }}
            >
              {kindLabel(k)}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={kind !== null} onOpenChange={(open) => !open && setKind(null)}>
        <DialogContent>
          {kind && (
            <form
              className="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                if (!title.trim()) return;
                artifacts.create.mutate(
                  { kind, title: title.trim(), folder_id: folder, brief: brief.trim() || null },
                  {
                    onSuccess: (made) => {
                      setKind(null);
                      void navigate({
                        to: "/chats/$sessionId",
                        params: { sessionId: made.session.id },
                      });
                    },
                  },
                );
              }}
            >
              <DialogHeader>
                <DialogTitle>{t("artifacts.new.heading", { kind: kindLabel(kind) })}</DialogTitle>
                <DialogDescription>{t("artifacts.empty.body")}</DialogDescription>
              </DialogHeader>
              <Label htmlFor="artifact-title">{t("artifacts.new.title")}</Label>
              <Input id="artifact-title" value={title} onChange={(e) => setTitle(e.target.value)} />
              <Label htmlFor="artifact-brief">{t("artifacts.new.brief")}</Label>
              <Textarea
                id="artifact-brief"
                placeholder={t("artifacts.new.briefHint")}
                value={brief}
                onChange={(e) => setBrief(e.target.value)}
              />
              <div className="flex justify-end gap-2">
                <Button type="button" variant="ghost" onClick={() => setKind(null)}>
                  {t("artifacts.new.cancel")}
                </Button>
                <Button type="submit" disabled={!title.trim() || artifacts.create.isPending}>
                  {artifacts.create.isPending
                    ? t("artifacts.new.creating")
                    : t("artifacts.new.create")}
                </Button>
              </div>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}

function SharePanel({ artifact }: { artifact: Artifact }) {
  const [open, setOpen] = useState(false);
  const { share, save, revoke } = useShare(artifact.id, open);
  const platform = usePlatform();
  const current = share.data ?? null;
  const [role, setRole] = useState<ShareRole | null>(null);
  const picked = role ?? current?.role ?? "viewer";
  const link = current ? `${window.location.origin}/shared/a/${current.token}` : null;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t("artifacts.share.heading", { title: artifact.title })}
        >
          <Share2 />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="flex w-80 flex-col gap-3">
        <h3 className="font-medium">{t("artifacts.share.heading", { title: artifact.title })}</h3>
        <p className="text-xs text-ink-muted">{t("artifacts.share.explain")}</p>
        <Label htmlFor={`share-role-${artifact.id}`}>{t("artifacts.share.roleLabel")}</Label>
        <Select value={picked} onValueChange={(v) => setRole(v as ShareRole)}>
          <SelectTrigger id={`share-role-${artifact.id}`} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {ROLES.map((r) => (
              <SelectItem key={r} value={r}>
                {roleLabel(r)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {link && (
          <Input
            readOnly
            aria-label={t("artifacts.share.link")}
            value={link}
            className="font-mono text-xs"
          />
        )}
        <div className="flex flex-wrap gap-2">
          <Button size="sm" onClick={() => save.mutate(picked)}>
            {current ? t("artifacts.share.update") : t("artifacts.share.create")}
          </Button>
          {link && (
            <Button size="sm" variant="outline" onClick={() => void platform.copyText(link)}>
              {t("artifacts.share.copy")}
            </Button>
          )}
          {current && (
            <Button
              size="sm"
              variant="ghost"
              className="text-fault"
              onClick={() => revoke.mutate()}
            >
              {t("artifacts.share.revoke")}
            </Button>
          )}
        </div>
        {save.isError && (
          <p className="text-sm text-fault">
            {t("artifacts.share.couldNotShare", { error: String(save.error) })}
          </p>
        )}
      </PopoverContent>
    </Popover>
  );
}

const who = (c: { by_owner: boolean; author: string }) =>
  c.by_owner ? t("artifacts.comments.you") : c.author;

function Comments({ artifact, onClose }: { artifact: Artifact; onClose: () => void }) {
  const { comments, add, resolve, send } = useComments(artifact.id, true);
  const navigate = useNavigate();
  const [text, setText] = useState("");
  const [replyTo, setReplyTo] = useState<number | null>(null);
  const [reply, setReply] = useState("");
  const threads = threadsOf(comments.data ?? []);
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-md">
        <SheetHeader>
          <SheetTitle>{t("artifacts.comments.heading", { title: artifact.title })}</SheetTitle>
          <SheetDescription>{t("artifacts.comments.mentionHint")}</SheetDescription>
        </SheetHeader>
        <div className="flex flex-col gap-4 px-4 pb-6">
          {threads.length === 0 && (
            <p className="text-sm text-ink-muted">{t("artifacts.comments.none")}</p>
          )}
          <ul className="flex flex-col gap-3">
            {threads.map(({ first, replies }) => (
              <li
                key={first.id}
                className={cn(
                  "flex flex-col gap-2 rounded-md border border-line p-3",
                  first.resolved && "opacity-70",
                )}
              >
                {[first, ...replies].map((c) => (
                  <div
                    key={c.id}
                    className={cn(
                      "flex flex-col gap-0.5",
                      c.id !== first.id && "ml-3 border-l border-line pl-3",
                    )}
                  >
                    <span className="text-xs text-ink-muted">
                      {t("artifacts.share.comments.by", {
                        author: who(c),
                        when: relative(c.created_at),
                      })}
                    </span>
                    <p className="text-sm whitespace-pre-wrap">{c.body}</p>
                  </div>
                ))}
                <div className="flex flex-wrap gap-1">
                  {first.resolved && (
                    <Badge variant="secondary">{t("artifacts.comments.resolved")}</Badge>
                  )}
                  <Button size="xs" variant="ghost" onClick={() => setReplyTo(first.id)}>
                    {t("artifacts.comments.reply")}
                  </Button>
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => resolve.mutate({ comment: first.id, resolved: !first.resolved })}
                  >
                    {first.resolved
                      ? t("artifacts.comments.reopen")
                      : t("artifacts.comments.resolve")}
                  </Button>
                  {first.sent_session_id ? (
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => {
                        onClose();
                        void navigate({
                          to: "/chats/$sessionId",
                          params: { sessionId: first.sent_session_id as string },
                        });
                      }}
                    >
                      {t("artifacts.comments.openChat")}
                    </Button>
                  ) : (
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => send.mutate((replies.at(-1) ?? first).id)}
                    >
                      {t("artifacts.comments.sendToAgent")}
                    </Button>
                  )}
                </div>
                {replyTo === first.id && (
                  <form
                    className="flex gap-2"
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!reply.trim()) return;
                      add.mutate(
                        { body: reply.trim(), parent_id: first.id },
                        {
                          onSuccess: () => {
                            setReply("");
                            setReplyTo(null);
                          },
                        },
                      );
                    }}
                  >
                    <Input
                      aria-label={t("artifacts.comments.replyLabel")}
                      value={reply}
                      onChange={(e) => setReply(e.target.value)}
                      className="h-8"
                    />
                    <Button size="sm" type="submit">
                      {t("artifacts.comments.reply")}
                    </Button>
                  </form>
                )}
              </li>
            ))}
          </ul>
          {send.isSuccess && <p className="text-sm text-done">{t("artifacts.comments.sent")}</p>}
          <form
            className="flex flex-col gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (text.trim())
                add.mutate(
                  { body: text.trim(), parent_id: null },
                  { onSuccess: () => setText("") },
                );
            }}
          >
            <Textarea
              aria-label={t("artifacts.comments.newLabel")}
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
            <Button size="sm" type="submit" className="self-start" disabled={!text.trim()}>
              {t("artifacts.comments.add")}
            </Button>
          </form>
        </div>
      </SheetContent>
    </Sheet>
  );
}

function Preview({
  artifact,
  src,
  onClose,
}: {
  artifact: Artifact;
  src: string;
  onClose: () => void;
}) {
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex h-[85vh] max-w-5xl flex-col sm:max-w-5xl">
        <DialogHeader>
          <DialogTitle>{artifact.title}</DialogTitle>
          <DialogDescription>
            {t("artifacts.card.published", { when: relative(artifact.updated_at) })}
          </DialogDescription>
        </DialogHeader>
        <iframe
          title={artifact.title}
          src={src}
          sandbox="allow-scripts"
          className="min-h-0 flex-1 rounded-md border border-line bg-white"
        />
      </DialogContent>
    </Dialog>
  );
}

function MoveMenu({ artifact }: { artifact: Artifact }) {
  const folders = useFolders();
  const artifacts = useArtifacts();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t("artifacts.folders.moveTitle", { title: artifact.title })}
        >
          <FolderInput />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuLabel>{t("artifacts.folders.moveTo")}</DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => artifacts.move.mutate({ id: artifact.id, folder: null })}>
          {t("artifacts.folders.noFolder")}
        </DropdownMenuItem>
        {(folders.list.data ?? []).map((f) => (
          <DropdownMenuItem
            key={f.id}
            disabled={f.id === artifact.folder_id}
            onSelect={() => artifacts.move.mutate({ id: artifact.id, folder: f.id })}
          >
            {f.name}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function FolderBar({
  folder,
  onPick,
}: {
  folder: string | null;
  onPick: (id: string | null) => void;
}) {
  const folders = useFolders();
  const [naming, setNaming] = useState<{ id: string | null; name: string } | null>(null);
  const list = folders.list.data ?? [];
  const current = list.find((f) => f.id === folder) ?? null;
  return (
    <div
      role="toolbar"
      aria-label={t("artifacts.folders.heading")}
      className="flex flex-wrap items-center gap-1"
    >
      <Button
        size="sm"
        variant={folder === null ? "secondary" : "ghost"}
        aria-pressed={folder === null}
        onClick={() => onPick(null)}
      >
        {t("artifacts.folders.all")}
      </Button>
      {list.map((f) => (
        <Button
          key={f.id}
          size="sm"
          variant={folder === f.id ? "secondary" : "ghost"}
          aria-pressed={folder === f.id}
          onClick={() => onPick(f.id)}
        >
          {f.name}
        </Button>
      ))}
      {naming ? (
        <form
          className="flex gap-1"
          onSubmit={(e) => {
            e.preventDefault();
            const name = naming.name.trim();
            if (!name) return;
            const done = { onSuccess: () => setNaming(null) };
            if (naming.id) folders.rename.mutate({ id: naming.id, name }, done);
            else folders.create.mutate(name, done);
          }}
        >
          <Input
            aria-label={t("artifacts.folders.name")}
            value={naming.name}
            onChange={(e) => setNaming({ ...naming, name: e.target.value })}
            className="h-8 w-40"
          />
          <Button size="sm" type="submit">
            {naming.id ? t("artifacts.folders.save") : t("artifacts.folders.create")}
          </Button>
          <Button size="sm" type="button" variant="ghost" onClick={() => setNaming(null)}>
            {t("artifacts.folders.cancel")}
          </Button>
        </form>
      ) : (
        <>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("artifacts.folders.new")}
            onClick={() => setNaming({ id: null, name: "" })}
          >
            <FolderPlus />
          </Button>
          {current && (
            <>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("artifacts.folders.rename")}
                onClick={() => setNaming({ id: current.id, name: current.name })}
              >
                <Pencil />
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t("artifacts.folders.delete")}
                onClick={() => {
                  if (
                    window.confirm(t("artifacts.folders.confirmDelete", { name: current.name }))
                  ) {
                    folders.remove.mutate(current.id, { onSuccess: () => onPick(null) });
                  }
                }}
              >
                <Trash2 />
              </Button>
            </>
          )}
        </>
      )}
    </div>
  );
}

/** Every page the agent published: search, filters, folders, preview, sharing and comments. */
export function ArtifactsPage() {
  const host = useHost();
  const artifacts = useArtifacts();
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState(ALL);
  const [owner, setOwner] = useState<Owner>("all");
  const [sort, setSort] = useState<Sort>("updated");
  const [layout, setLayout] = useState<"grid" | "list">("grid");
  const [folder, setFolder] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState<Artifact | null>(null);
  const [commenting, setCommenting] = useState<Artifact | null>(null);
  const data = artifacts.list.data;
  const list = useMemo(() => data ?? [], [data]);
  const shown = useMemo(
    () => visibleArtifacts(list, { query, kind, owner, folder, sort }),
    [list, query, kind, owner, folder, sort],
  );
  const src = (a: Artifact) => `${host.base}${a.url}`;
  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex items-center gap-3">
        <h1 className="flex-1 text-xl font-medium">{t("artifacts.page.title")}</h1>
        <span className="text-sm text-ink-muted">{tn("artifacts.page.count", shown.length)}</span>
        <NewArtifact folder={folder} />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Input
          type="search"
          aria-label={t("artifacts.page.search")}
          placeholder={t("artifacts.page.searchPlaceholder")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="h-8 w-64"
        />
        <Select value={kind} onValueChange={setKind}>
          <SelectTrigger size="sm" aria-label={t("artifacts.page.type")} className="w-36">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>{t("artifacts.kind.all")}</SelectItem>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {kindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Select value={owner} onValueChange={(v) => setOwner(v as Owner)}>
          <SelectTrigger size="sm" aria-label={t("artifacts.page.anyone")} className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">{t("artifacts.anyone.all")}</SelectItem>
            <SelectItem value="mine">{t("artifacts.anyone.mine")}</SelectItem>
            <SelectItem value="shared">{t("artifacts.anyone.shared")}</SelectItem>
          </SelectContent>
        </Select>
        <Select value={sort} onValueChange={(v) => setSort(v as Sort)}>
          <SelectTrigger size="sm" aria-label={t("artifacts.page.sort")} className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="updated">{t("artifacts.sort.updated")}</SelectItem>
            <SelectItem value="opened">{t("artifacts.sort.opened")}</SelectItem>
            <SelectItem value="title">{t("artifacts.sort.title")}</SelectItem>
          </SelectContent>
        </Select>
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          aria-label={t("artifacts.page.layout")}
          value={layout}
          onValueChange={(v) => v && setLayout(v as "grid" | "list")}
          className="ml-auto"
        >
          <ToggleGroupItem value="grid" aria-label={t("artifacts.page.grid")}>
            <LayoutGrid />
          </ToggleGroupItem>
          <ToggleGroupItem value="list" aria-label={t("artifacts.page.list")}>
            <List />
          </ToggleGroupItem>
        </ToggleGroup>
      </div>
      <FolderBar folder={folder} onPick={setFolder} />
      {artifacts.list.isPending ? null : list.length === 0 ? (
        <div className="flex flex-col items-start gap-1">
          <h2 className="font-medium">{t("artifacts.page.none")}</h2>
          <p className="text-sm text-ink-muted">{t("artifacts.empty.body")}</p>
        </div>
      ) : shown.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {folder ? t("artifacts.folders.empty") : t("artifacts.page.noMatch")}
        </p>
      ) : (
        <ul
          aria-label={t("artifacts.page.title")}
          className={
            layout === "grid"
              ? "grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4"
              : "flex flex-col gap-2"
          }
        >
          {shown.map((a) => (
            <li
              key={a.id}
              className={cn(
                "flex overflow-hidden rounded-lg border border-line",
                layout === "grid" ? "flex-col" : "items-center",
              )}
            >
              {layout === "grid" && (
                <button
                  type="button"
                  aria-label={t("web.artifacts.preview", { title: a.title })}
                  onClick={() => setPreviewing(a)}
                  className="relative aspect-[4/3] overflow-hidden bg-surface-sunken"
                >
                  <iframe
                    title={a.title}
                    src={src(a)}
                    sandbox="allow-scripts"
                    tabIndex={-1}
                    aria-hidden
                    loading="lazy"
                    className="pointer-events-none absolute top-0 left-0 h-[400%] w-[400%] origin-top-left scale-25 border-0 bg-white"
                  />
                </button>
              )}
              <div className="flex min-w-0 flex-1 items-start gap-2 p-3">
                <button
                  type="button"
                  className="flex min-w-0 flex-1 flex-col text-left"
                  onClick={() => setPreviewing(a)}
                >
                  <span className="truncate text-sm font-medium">{a.title}</span>
                  <span className="text-xs text-ink-muted">
                    {kindLabel(a.kind)} ·{" "}
                    {t("artifacts.card.published", { when: relative(a.updated_at) })}
                  </span>
                </button>
                {a.shared && <Badge variant="secondary">{t("artifacts.share.shared")}</Badge>}
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("artifacts.comments.button")} ${a.title}`}
                  onClick={() => setCommenting(a)}
                >
                  <MessageSquare />
                </Button>
                {a.owned && <SharePanel artifact={a} />}
                <MoveMenu artifact={a} />
              </div>
            </li>
          ))}
        </ul>
      )}
      {previewing && (
        <Preview artifact={previewing} src={src(previewing)} onClose={() => setPreviewing(null)} />
      )}
      {commenting && <Comments artifact={commenting} onClose={() => setCommenting(null)} />}
    </div>
  );
}
