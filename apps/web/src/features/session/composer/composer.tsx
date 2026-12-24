import { ArrowUp, FileText, ImagePlus, Paperclip, Square, Wrench, X, Zap } from "lucide-react";
import { type ClipboardEvent, type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { type MessageKey, number, t } from "@/i18n";
import type { ReasoningEffort, SearchMode, Session, SessionModel } from "@/protocol";
import type { LiveSession } from "../use-live-session";
import {
  toggledToolsets,
  toolsetOn,
  useAddDocument,
  useCompact,
  useDocuments,
  useModelCatalog,
  useRemoveDocument,
  useSearchSettings,
  useSetModel,
  useSetSearchSettings,
  useSetToolsets,
  useSkills,
  useToolsetChoice,
  useToolsets,
} from "./api";
import { loadDraft, saveDraft } from "./draft";
import {
  imageProblem,
  imagesUnsupported,
  MAX_IMAGES,
  type PendingImage,
  readImage,
} from "./images";
import { type SlashCommand, slashCommands, typedCommand } from "./slash";

const EFFORT: Record<ReasoningEffort, MessageKey> = {
  low: "web.composer.effort.low",
  medium: "web.composer.effort.medium",
  high: "web.composer.effort.high",
  xhigh: "web.composer.effort.xhigh",
  max: "web.composer.effort.max",
};
const SEARCH: Record<SearchMode, MessageKey> = {
  speed: "session.search.speed",
  balanced: "session.search.balanced",
  quality: "session.search.quality",
};
const DOCUMENT_TYPES =
  ".pdf,.txt,.md,.markdown,.csv,.tsv,.json,.html,.htm,.xml,.rst,.log,.yaml,.yml";

/**
 * The box a message is typed in. Enter sends and Shift+Enter starts a new
 * line; a message sent while a turn runs steers it. The draft is kept per
 * session. "/" opens commands and skills. The tool row holds the model,
 * effort, a chat's search mode, the toolsets and how full the context is.
 */
export function Composer({
  session,
  details,
}: {
  session: LiveSession;
  details: Session | undefined;
}) {
  const sessionId = session.sessionId;
  const chat = details?.kind === "chat";
  const busy = session.state.running;
  const [text, setText] = useState(() => loadDraft(sessionId));
  const [quick, setQuick] = useState(false);
  const [skill, setSkill] = useState<string | null>(null);
  const [images, setImages] = useState<PendingImage[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [picked, setPicked] = useState(0);
  const [modelOpen, setModelOpen] = useState(false);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const imageInput = useRef<HTMLInputElement>(null);
  const documentInput = useRef<HTMLInputElement>(null);
  const hintId = useId();

  const catalog = useModelCatalog();
  const setModel = useSetModel(sessionId);
  const skills = useSkills();
  const compact = useCompact(sessionId);
  const documents = useDocuments(sessionId, chat);
  const addDocument = useAddDocument(sessionId);
  const removeDocument = useRemoveDocument(sessionId);

  useEffect(() => saveDraft(sessionId, text), [sessionId, text]);

  const typed = typedCommand(text);
  const commands = typed === null ? [] : slashCommands(typed, busy, skills.data ?? []);
  const model = details?.model ?? catalog.data?.default ?? null;
  const unsupported = imagesUnsupported(model, catalog.data);

  const addImages = (files: File[]) => {
    if (files.length === 0) return;
    if (unsupported) return setProblem(unsupported);
    const problems = files.map(imageProblem);
    let accepted = files.filter((_, i) => problems[i] === null);
    let why = problems.find((p) => p !== null) ?? null;
    const room = Math.max(0, MAX_IMAGES - images.length);
    if (accepted.length > room) {
      accepted = accepted.slice(0, room);
      why = t("web.composer.image.tooMany", { max: number(MAX_IMAGES) });
    }
    setProblem(why);
    void Promise.all(accepted.map(readImage))
      .then((read) => setImages((current) => [...current, ...read].slice(0, MAX_IMAGES)))
      .catch((error: Error) => setProblem(error.message));
  };

  const run = (command: SlashCommand) => {
    if (command.unavailable) return setProblem(command.unavailable);
    setProblem(null);
    if (command.runs === "skill") {
      setSkill(command.name);
      setText("");
    } else if (command.runs === "agent") {
      session.send({ text: `/${command.name}` });
      setText("");
    } else if (command.name === "compact") {
      setText("");
      compact.mutate(undefined, { onError: (error) => setProblem(error.message) });
    } else if (command.name === "model") {
      setText("");
      setModelOpen(true);
    }
  };

  const send = () => {
    if (typed !== null && commands.length > 0)
      return run(commands[Math.min(picked, commands.length - 1)] as SlashCommand);
    const message = text.trim();
    if (!message && images.length === 0) return;
    session.send({
      text: message,
      tools: !quick,
      ...(skill ? { skill } : {}),
      ...(images.length ? { images: images.map((i) => i.attachment) } : {}),
    });
    setText("");
    setImages([]);
    setSkill(null);
    setQuick(false);
    setProblem(null);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (commands.length > 0 && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      setPicked(
        (p) => (p + (event.key === "ArrowDown" ? 1 : commands.length - 1)) % commands.length,
      );
      return;
    }
    if (commands.length > 0 && event.key === "Escape") {
      setText("");
      return;
    }
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      send();
    }
  };

  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const files = [...event.clipboardData.files].filter((f) => f.type.startsWith("image/"));
    if (files.length > 0) {
      event.preventDefault();
      addImages(files);
    }
  };

  return (
    <div className="mx-auto w-full max-w-3xl px-4 pb-4">
      {commands.length > 0 && (
        <div
          role="listbox"
          id={`${hintId}-commands`}
          aria-label={t("web.composer.commands")}
          className="mb-2 max-h-60 overflow-y-auto rounded-lg border border-line bg-popover p-1 shadow-sm"
        >
          {commands.map((command, i) => (
            <div
              key={command.name}
              role="option"
              tabIndex={-1}
              aria-selected={i === picked % commands.length}
              aria-disabled={command.unavailable !== null}
              onMouseDown={(e) => {
                e.preventDefault();
                run(command);
              }}
              className="flex cursor-pointer items-baseline gap-2 rounded-md px-2 py-1.5 text-sm aria-disabled:opacity-50 aria-selected:bg-surface-raised"
            >
              <span className="font-mono font-medium">/{command.name}</span>
              <span className="min-w-0 truncate text-ink-muted">
                {command.unavailable ?? command.description}
              </span>
            </div>
          ))}
        </div>
      )}
      <div
        className="rounded-xl border border-line bg-surface shadow-xs focus-within:border-line-strong"
        onDragOver={(e) => e.preventDefault()}
        onDrop={(e) => {
          e.preventDefault();
          addImages([...e.dataTransfer.files].filter((f) => f.type.startsWith("image/")));
        }}
      >
        {(images.length > 0 ||
          skill ||
          (documents.data?.length ?? 0) > 0 ||
          addDocument.isPending) && (
          <ul className="flex flex-wrap gap-1.5 px-3 pt-3" aria-label={t("web.composer.attached")}>
            {skill && (
              <Chip
                label={t("web.composer.skill", { name: skill })}
                onRemove={() => setSkill(null)}
              />
            )}
            {images.map((image) => (
              <li key={image.id} className="relative">
                <img
                  src={image.url}
                  alt={image.attachment.name}
                  className="size-12 rounded-md border border-line object-cover"
                />
                <button
                  type="button"
                  aria-label={t("web.composer.remove", { name: image.attachment.name })}
                  onClick={() => setImages((all) => all.filter((i) => i.id !== image.id))}
                  className="absolute -top-1.5 -right-1.5 grid size-4 place-items-center rounded-full bg-ink text-background"
                >
                  <X aria-hidden className="size-3" />
                </button>
              </li>
            ))}
            {documents.data?.map((doc) => (
              <Chip
                key={doc.name}
                icon={FileText}
                label={
                  doc.pages === 0
                    ? doc.name
                    : doc.pages === 1
                      ? t("session.documents.onePage", { name: doc.name })
                      : t("session.documents.pages", { name: doc.name, count: number(doc.pages) })
                }
                onRemove={() => removeDocument.mutate(doc.name)}
                removeLabel={t("session.documents.remove", { name: doc.name })}
              />
            ))}
            {addDocument.isPending && addDocument.variables && (
              <li className="px-2 text-xs leading-7 text-ink-muted">
                {t("session.documents.reading", { name: addDocument.variables.name })}
              </li>
            )}
          </ul>
        )}
        <Textarea
          ref={textarea}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setPicked(0);
          }}
          onKeyDown={onKeyDown}
          onPaste={onPaste}
          rows={2}
          placeholder={t("session.composer.askIngeniousToDoSomething")}
          aria-label={t("session.composer.composer")}
          aria-describedby={busy ? hintId : undefined}
          aria-controls={commands.length > 0 ? `${hintId}-commands` : undefined}
          className="max-h-60 min-h-14 resize-none border-0 bg-transparent px-3 py-3 shadow-none focus-visible:ring-0"
        />
        <div className="flex flex-wrap items-center gap-1 px-2 pb-2">
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className="size-8"
                aria-label={t("web.composer.attach")}
              >
                <Paperclip aria-hidden className="size-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start">
              <DropdownMenuItem onSelect={() => imageInput.current?.click()}>
                <ImagePlus aria-hidden className="size-4" />
                {t("web.composer.attachImage")}
              </DropdownMenuItem>
              {chat && (
                <DropdownMenuItem onSelect={() => documentInput.current?.click()}>
                  <FileText aria-hidden className="size-4" />
                  {t("session.documents.attach")}
                </DropdownMenuItem>
              )}
            </DropdownMenuContent>
          </DropdownMenu>
          <input
            ref={imageInput}
            type="file"
            accept="image/png,image/jpeg,image/gif,image/webp"
            multiple
            hidden
            aria-label={t("web.composer.attachImage")}
            onChange={(e) => {
              addImages([...(e.target.files ?? [])]);
              e.target.value = "";
            }}
          />
          <input
            ref={documentInput}
            type="file"
            accept={DOCUMENT_TYPES}
            multiple
            hidden
            aria-label={t("session.documents.attach")}
            onChange={(e) => {
              for (const file of e.target.files ?? []) {
                addDocument.mutate(file, {
                  onError: (error) =>
                    setProblem(
                      t("session.documents.failed", { name: file.name, error: error.message }),
                    ),
                });
              }
              e.target.value = "";
            }}
          />
          {chat && (
            <Button
              variant="ghost"
              size="sm"
              aria-pressed={quick}
              title={t("session.composer.replyFastWithNoTools")}
              onClick={() => setQuick((q) => !q)}
              className="h-8 gap-1 aria-pressed:bg-cobalt-wash aria-pressed:text-ink"
            >
              <Zap aria-hidden className="size-3.5" />
              <span className="max-sm:sr-only">{t("session.composer.quickAnswer")}</span>
            </Button>
          )}
          {catalog.data && model && (
            <ModelPicker
              catalog={catalog.data}
              value={model}
              open={modelOpen}
              onOpenChange={setModelOpen}
              disabled={busy || setModel.isPending}
              onChange={(next) =>
                setModel.mutate(next, { onError: (error) => setProblem(error.message) })
              }
            />
          )}
          {chat && <SearchModePicker sessionId={sessionId} disabled={busy} />}
          <ToolsetsPicker sessionId={sessionId} />
          <ContextMeter
            tokens={session.state.context.tokens}
            window={session.state.context.window}
          />
          <div className="ml-auto flex items-center gap-1">
            {busy && (
              <Button size="sm" variant="outline" className="h-8 gap-1.5" onClick={session.stop}>
                <Square aria-hidden className="size-3 fill-current" />
                {t("session.composer.stopTheAgent")}
              </Button>
            )}
            <Button
              size="icon"
              className="size-8 rounded-full"
              aria-label={t("session.composer.sendMessage")}
              disabled={!text.trim() && images.length === 0}
              onClick={send}
            >
              <ArrowUp aria-hidden className="size-4" />
            </Button>
          </div>
        </div>
      </div>
      {busy && (
        <p id={hintId} className="mt-1.5 px-1 text-xs text-ink-muted">
          {t("web.composer.steerHint")}
        </p>
      )}
      {problem && (
        <p role="alert" className="mt-1.5 px-1 text-xs text-fault">
          {problem}
        </p>
      )}
    </div>
  );
}

function Chip({
  label,
  icon: Icon,
  onRemove,
  removeLabel,
}: {
  label: string;
  icon?: typeof FileText;
  onRemove: () => void;
  removeLabel?: string;
}) {
  return (
    <li className="inline-flex h-7 items-center gap-1.5 rounded-md border border-line bg-surface-raised pr-1 pl-2 text-xs">
      {Icon && <Icon aria-hidden className="size-3.5 text-ink-muted" />}
      <span className="max-w-56 truncate">{label}</span>
      <button
        type="button"
        aria-label={removeLabel ?? t("web.composer.remove", { name: label })}
        onClick={onRemove}
        className="grid size-5 place-items-center rounded text-ink-muted hover:bg-surface-sunken hover:text-ink"
      >
        <X aria-hidden className="size-3" />
      </button>
    </li>
  );
}

function ModelPicker({
  catalog,
  value,
  onChange,
  open,
  onOpenChange,
  disabled,
}: {
  catalog: NonNullable<ReturnType<typeof useModelCatalog>["data"]>;
  value: SessionModel;
  onChange: (next: SessionModel) => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  disabled: boolean;
}) {
  const providers = catalog.providers.filter((p) => p.models.length > 0);
  const current = providers
    .find((p) => p.id === value.provider)
    ?.models.find((m) => m.id === value.model);
  const efforts = current?.efforts ?? [];
  return (
    <>
      <Select
        open={open}
        onOpenChange={onOpenChange}
        value={`${value.provider}/${value.model}`}
        disabled={disabled}
        onValueChange={(picked) => {
          const [provider, ...rest] = picked.split("/");
          const modelId = rest.join("/");
          const next = providers
            .find((p) => p.id === provider)
            ?.models.find((m) => m.id === modelId);
          const effort = next?.efforts.includes(value.effort)
            ? value.effort
            : (next?.efforts[0] ?? value.effort);
          onChange({ provider: provider ?? value.provider, model: modelId, effort });
        }}
      >
        <SelectTrigger
          size="sm"
          className="h-8 max-w-48 border-0 shadow-none"
          aria-label={t("web.composer.model")}
        >
          <SelectValue placeholder={value.model} />
        </SelectTrigger>
        <SelectContent>
          {providers.map((provider) => (
            <SelectGroup key={provider.id}>
              <SelectLabel>{provider.name}</SelectLabel>
              {provider.models.map((m) => (
                <SelectItem key={m.id} value={`${provider.id}/${m.id}`}>
                  {m.name}
                </SelectItem>
              ))}
            </SelectGroup>
          ))}
        </SelectContent>
      </Select>
      {efforts.length > 1 && (
        <Select
          value={value.effort}
          disabled={disabled}
          onValueChange={(effort) => onChange({ ...value, effort: effort as ReasoningEffort })}
        >
          <SelectTrigger
            size="sm"
            className="h-8 border-0 shadow-none"
            aria-label={t("web.composer.effort.label")}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {efforts.map((effort) => (
              <SelectItem key={effort} value={effort}>
                {t(EFFORT[effort])}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
    </>
  );
}

function SearchModePicker({ sessionId, disabled }: { sessionId: string; disabled: boolean }) {
  const settings = useSearchSettings(sessionId, true);
  const save = useSetSearchSettings(sessionId);
  if (!settings.data) return null;
  const current = settings.data;
  return (
    <Select
      value={current.mode}
      disabled={disabled || save.isPending}
      onValueChange={(mode) => save.mutate({ ...current, mode: mode as SearchMode })}
    >
      <SelectTrigger
        size="sm"
        className="h-8 border-0 shadow-none"
        aria-label={t("session.search.label")}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {(Object.keys(SEARCH) as SearchMode[]).map((mode) => (
          <SelectItem key={mode} value={mode}>
            {t(SEARCH[mode])}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function ToolsetsPicker({ sessionId }: { sessionId: string }) {
  const all = useToolsets();
  const choice = useToolsetChoice(sessionId);
  const save = useSetToolsets(sessionId);
  const on = choice.data?.toolsets ?? null;
  const count = (all.data ?? []).filter((set) => toolsetOn(set, on)).length;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          className="h-8 gap-1"
          aria-label={t("session.toolsets.label")}
        >
          <Wrench aria-hidden className="size-3.5" />
          {all.data && (
            <span className="text-xs text-ink-muted">
              {on === null
                ? t("session.toolsets.all")
                : t("session.toolsets.count", { count: number(count) })}
            </span>
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-80">
        <p className="mb-2 text-sm font-medium">{t("session.toolsets.label")}</p>
        <p className="mb-3 text-xs text-ink-muted">{t("session.toolsets.hint")}</p>
        {all.isPending ? (
          <p className="text-sm text-ink-muted">{t("session.toolsets.loading")}</p>
        ) : (
          <ul className="flex flex-col gap-2">
            {(all.data ?? []).map((set) => (
              <li key={set.id} className="flex items-start gap-2">
                <Switch
                  id={`toolset-${set.id}`}
                  checked={toolsetOn(set, on)}
                  disabled={!set.optional || save.isPending}
                  onCheckedChange={() => save.mutate(toggledToolsets(all.data ?? [], on, set.id))}
                />
                <Label
                  htmlFor={`toolset-${set.id}`}
                  className="flex flex-col items-start gap-0.5 font-normal"
                >
                  <span className="text-sm">{set.name}</span>
                  <span className="text-xs text-ink-muted">{set.description}</span>
                </Label>
              </li>
            ))}
          </ul>
        )}
      </PopoverContent>
    </Popover>
  );
}

function ContextMeter({ tokens, window }: { tokens: number; window: number | null }) {
  if (tokens === 0) return null;
  const label = window
    ? t("aiElements.context.used", { used: number(tokens), window: number(window) })
    : t("aiElements.context.usedNoWindow", { used: number(tokens) });
  const share = window ? Math.min(1, tokens / window) : 0;
  return (
    <span title={label} aria-label={label} role="img" className="inline-flex h-8 items-center px-1">
      <svg viewBox="0 0 20 20" className="size-4" aria-hidden="true">
        <circle cx="10" cy="10" r="8" fill="none" strokeWidth="2.5" className="stroke-line" />
        {window && (
          <circle
            cx="10"
            cy="10"
            r="8"
            fill="none"
            strokeWidth="2.5"
            strokeDasharray={`${share * 50.27} 50.27`}
            transform="rotate(-90 10 10)"
            className={
              share > 0.85 ? "stroke-fault" : share > 0.6 ? "stroke-decide" : "stroke-cobalt"
            }
          />
        )}
      </svg>
    </span>
  );
}
