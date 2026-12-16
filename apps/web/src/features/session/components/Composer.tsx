import { ArrowUpIcon, ImagePlusIcon, SquareIcon, ZapIcon } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { api } from "@/api/client";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@/components/ui/input-group";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import ComposerSearch, { sessionPath } from "@/features/session/components/ComposerSearch";
import { PendingImageChips } from "@/features/session/components/ImageChips";
import { useImageAttachments } from "@/features/session/hooks/use-image-attachments";
import type { SendOptions } from "@/features/session/hooks/use-session";
import { IMAGE_MEDIA_TYPES } from "@/features/session/images";
import { t } from "@/i18n";
import {
  findMentionToken,
  insertMention,
  type MentionToken,
  matchFiles,
  splitPath,
} from "@/lib/file-mentions";
import { navigate } from "@/lib/router";
import {
  type CommandContext,
  findSlashCommand,
  matchSlashCommands,
  type SlashCommand,
  skillCommands,
} from "@/lib/slash-commands";

interface ComposerProps {
  /** Sends the trimmed text; returns false when it could not be sent. */
  onSend: (text: string, options?: SendOptions) => boolean;
  /** True while a turn runs: a message sent now steers it. */
  busy?: boolean;
  /** Stops the running turn. */
  onStop?: () => void;
  /** The project whose files `@` offers; without it `@` does nothing special. */
  projectId?: string;
  /** The session whose skills `/` offers beside the commands. */
  sessionId?: string;
  /** Focus the message box when the composer appears. */
  focusOnMount?: boolean;
  /** Controls at the left of the box's bottom row. */
  startControls?: ReactNode;
  /** Controls at the right of the box's bottom row, before the send button. */
  endControls?: ReactNode;
  /** Opens the model list for `/model`; returns false when it cannot open.
   * Without it `/model` is dimmed. */
  onModelCommand?: () => boolean;
  /** False when the project is known not to be a git repository, which
   * dims `/review`. */
  gitRepository?: boolean;
  /** Exports the session's transcript for `/export`; returns false when it
   * cannot start. Without it `/export` is dimmed. */
  onExportCommand?: () => boolean;
  /** Compacts the session for `/compact`; returns false when it cannot
   * start. Without it `/compact` is dimmed. */
  onCompactCommand?: () => boolean;
  /** Undoes the last message for `/undo`; returns false when it cannot
   * start. Without it `/undo` is dimmed. */
  onUndoCommand?: () => boolean;
  /** Why `/undo` cannot undo the last message now; `null` when it can. */
  undoBlocked?: string | null;
  /** Offers the quick-answer toggle (a chat's composer, PRD §6.2 Chats). */
  quickAnswer?: boolean;
  /** Why the session's model cannot be sent images; `null` when it can or
   * its support is unknown (PRD §6.1 Image input). */
  imagesUnsupported?: string | null;
}

export default function Composer({
  onSend,
  busy = false,
  onStop,
  projectId,
  sessionId,
  focusOnMount = false,
  startControls,
  endControls,
  onModelCommand,
  gitRepository,
  onExportCommand,
  onCompactCommand,
  onUndoCommand,
  undoBlocked = null,
  quickAnswer = false,
  imagesUnsupported = null,
}: ComposerProps) {
  const [value, setValue] = useState("");
  /** Whether the next message asks for a quick answer; off after each send. */
  const [quick, setQuick] = useState(false);
  /** The text the slash-command menu was dismissed for with Escape. */
  const [dismissedFor, setDismissedFor] = useState<string | null>(null);
  const [caret, setCaret] = useState(0);
  const [files, setFiles] = useState<string[] | null>(null);
  /** The session's skills, read each time `/` opens the list. */
  const [skills, setSkills] = useState<SlashCommand[] | null>(null);
  const [dismissedMention, setDismissedMention] = useState<string | null>(null);
  const [mentionIndex, setMentionIndex] = useState(0);
  const [commandIndex, setCommandIndex] = useState(0);
  /** Why the command just tried could not run. */
  const [notice, setNotice] = useState<string | null>(null);
  /** Whether the search over files and sessions is open. */
  const [searching, setSearching] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  /** Whether files are being dragged over the composer. */
  const [dragging, setDragging] = useState(false);
  const attached = useImageAttachments(imagesUnsupported, setNotice);
  /** Where to put the caret once the inserted mention is rendered. */
  const pendingCaret = useRef<number | null>(null);
  const token: MentionToken | null = projectId ? findMentionToken(value, caret) : null;
  const mentionKey = token ? `${token.start}:${token.query}` : null;
  const mentions =
    token && files && mentionKey !== dismissedMention ? matchFiles(files, token.query) : [];
  const context: CommandContext = {
    busy,
    canChooseModel: Boolean(onModelCommand),
    gitRepository,
    canExport: Boolean(onExportCommand),
    canCompact: Boolean(onCompactCommand),
    canUndo: Boolean(onUndoCommand),
    undoBlocked,
  };
  /** The web UI's own commands, by name; each returns false when it could
   * not run. */
  const appCommands: Record<string, (() => boolean) | undefined> = {
    model: onModelCommand,
    export: onExportCommand,
    compact: onCompactCommand,
    undo: onUndoCommand,
    search: openSearch,
  };
  const commands = dismissedFor === value ? [] : matchSlashCommands(value, skills ?? []);
  const activeCommand = Math.min(commandIndex, commands.length - 1);

  useEffect(() => {
    if (focusOnMount) input.current?.focus();
  }, [focusOnMount]);
  useEffect(() => {
    if (pendingCaret.current === null) return;
    input.current?.setSelectionRange(pendingCaret.current, pendingCaret.current);
    pendingCaret.current = null;
  });

  const wantsFiles = (token !== null || searching) && files === null;
  useEffect(() => {
    if (!wantsFiles || !projectId) return;
    let cancelled = false;
    api
      .projectFiles(projectId)
      .then((list) => !cancelled && setFiles(list.files))
      .catch(() => !cancelled && setFiles([]));
    return () => {
      cancelled = true;
    };
  }, [wantsFiles, projectId]);

  const slashTyped = value.startsWith("/");
  useEffect(() => {
    if (!slashTyped || !sessionId) {
      setSkills(null);
      return;
    }
    let cancelled = false;
    api
      .sessionSkills(sessionId)
      .then((list) => !cancelled && setSkills(skillCommands(list)))
      .catch(() => !cancelled && setSkills([]));
    return () => {
      cancelled = true;
    };
  }, [slashTyped, sessionId]);

  const canSend = value.trim() !== "" || attached.images.length > 0;
  const images = () => attached.images.map((image) => image.attachment);

  function handleSubmit(event?: FormEvent) {
    event?.preventDefault();
    if (!canSend) return;
    if (attached.images.length > 0 && imagesUnsupported) {
      setNotice(imagesUnsupported);
      return;
    }
    const command = findSlashCommand(value, skills ?? []);
    if (command) {
      run(command, value.trim());
      return;
    }
    send(value.trim());
  }

  /** Sends `text` to the agent, as a quick answer when the toggle is on. */
  function send(text: string) {
    const asQuick = quickAnswer && quick;
    const options: SendOptions = asQuick ? { quickAnswer: true } : {};
    if (attached.images.length > 0) options.images = images();
    if (!(Object.keys(options).length > 0 ? onSend(text, options) : onSend(text))) return;
    setValue("");
    attached.clear();
    if (asQuick) setQuick(false);
  }

  /** Runs `command` as `text` (the command and any arguments), unless it
   * does not apply to the session now. */
  function run(command: SlashCommand, text: string) {
    const reason = command.unavailable(context);
    if (reason) {
      setNotice(`/${command.name}: ${reason}`);
      return;
    }
    if (command.runs === "app") {
      // Never sent to the agent. Arguments stay in the box rather than be lost.
      // A menu it opens returns focus to whatever has it now, so make that the box.
      input.current?.focus();
      if (appCommands[command.name]?.() && text === `/${command.name}`) setValue("");
      return;
    }
    if (command.runs === "skill") {
      // The skill goes with the words after its name, which may be none.
      const request = text.slice(command.name.length + 1).trim();
      const options: SendOptions = { skill: command.name };
      if (attached.images.length > 0) options.images = images();
      if (onSend(request, options)) {
        setValue("");
        attached.clear();
      }
      return;
    }
    send(text);
  }

  /** Opens the search over the project's files and the user's sessions. */
  function openSearch(): boolean {
    setSearching(true);
    return true;
  }

  /** Inserts a file found by the search as a mention at the caret. */
  function insertFound(path: string) {
    const before = value.slice(0, caret);
    const gap = before === "" || /\s$/.test(before) ? "" : " ";
    const inserted = `${gap}@${path} `;
    setValue(before + inserted + value.slice(caret));
    const next = caret + inserted.length;
    setCaret(next);
    pendingCaret.current = next;
    input.current?.focus();
  }

  /** Runs `command` as `text` (the command and any arguments), unless it
   * does not apply to the session now. */
  function run(command: SlashCommand, text: string) {
    const reason = command.unavailable(context);
    if (reason) {
      setNotice(`/${command.name}: ${reason}`);
      return;
    }
    if (command.runs === "app") {
      // Never sent to the agent. Arguments stay in the box rather than be lost.
      // A menu it opens returns focus to whatever has it now, so make that the box.
      input.current?.focus();
      if (appCommands[command.name]?.() && text === `/${command.name}`) setValue("");
      return;
    }
    send(text);
  }

  /** Opens the search over the project's files and the user's sessions. */
  function openSearch(): boolean {
    setSearching(true);
    return true;
  }

  /** Inserts a file found by the search as a mention at the caret. */
  function insertFound(path: string) {
    const before = value.slice(0, caret);
    const gap = before === "" || /\s$/.test(before) ? "" : " ";
    const inserted = `${gap}@${path} `;
    setValue(before + inserted + value.slice(caret));
    const next = caret + inserted.length;
    setCaret(next);
    pendingCaret.current = next;
    input.current?.focus();
  }

  function complete(name: string) {
    setValue(`/${name}`);
    input.current?.focus();
  }

  function mention(path: string) {
    if (!token) return;
    const next = insertMention(value, caret, token, path);
    setValue(next.text);
    setCaret(next.caret);
    setMentionIndex(0);
    pendingCaret.current = next.caret;
    input.current?.focus();
  }

  /** Fills the selected command, so arguments can follow it. */
  function completeSelected() {
    const selected = commands[activeCommand];
    if (selected) complete(selected.name);
  }

  /** Runs a command picked in the palette; a dimmed one cannot be picked. */
  function choose(command: SlashCommand) {
    if (command.unavailable(context)) return;
    if (command.runs === "skill") {
      // A skill runs with the next message: what to do with it follows.
      setValue(`/${command.name} `);
      input.current?.focus();
      return;
    }
    run(command, `/${command.name}`);
  }

  return (
    <>
      <ComposerSearch
        open={searching}
        onOpenChange={setSearching}
        files={projectId ? files : []}
        onChooseFile={insertFound}
        onChooseSession={(session) => navigate(sessionPath(session))}
      />
      <form
        className="relative mx-auto w-full max-w-3xl"
        aria-label={t("session.composer.composer")}
        onSubmit={handleSubmit}
        onDragOver={(event) => {
          if (!event.dataTransfer.types.includes("Files")) return;
          event.preventDefault();
          setDragging(true);
        }}
        onDragLeave={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
        }}
        onDrop={(event) => {
          if (event.dataTransfer.files.length === 0) return;
          event.preventDefault();
          setDragging(false);
          attached.add([...event.dataTransfer.files]);
        }}
      >
        <input
          ref={fileInput}
          type="file"
          accept={IMAGE_MEDIA_TYPES.join(",")}
          multiple
          hidden
          aria-label={t("session.composer.imageFiles")}
          onChange={(event) => {
            attached.add([...(event.target.files ?? [])]);
            event.target.value = "";
          }}
        />
        {commands.length > 0 && (
          <div
            id="slash-commands"
            role="listbox"
            aria-label={t("session.composer.slashCommands")}
            className="absolute bottom-full left-0 mb-2 w-full max-w-sm overflow-hidden rounded-md border bg-popover p-1 text-popover-foreground shadow-md"
          >
            {commands.map((command, index) => {
              const reason = command.unavailable(context);
              return (
                <div
                  key={command.name}
                  role="option"
                  aria-selected={index === activeCommand}
                  aria-disabled={reason !== null}
                  tabIndex={-1}
                  className="flex cursor-pointer items-baseline gap-2 rounded-sm px-2 py-1.5 text-sm aria-disabled:cursor-not-allowed aria-disabled:opacity-50 aria-selected:bg-accent aria-selected:text-accent-foreground"
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => choose(command)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") choose(command);
                  }}
                >
                  <span className="font-mono">/{command.name}</span>
                  <span className="min-w-0 truncate text-muted-foreground">
                    {command.description}
                  </span>
                  {reason && (
                    <span className="ml-auto shrink-0 text-xs text-muted-foreground">{reason}</span>
                  )}
                </div>
              );
            })}
          </div>
        )}
        {notice && commands.length === 0 && mentions.length === 0 && (
          <p
            role="status"
            className="absolute bottom-full left-0 mb-2 rounded-md border bg-popover px-2 py-1.5 text-sm text-popover-foreground shadow-md"
          >
            {notice}
          </p>
        )}
        {mentions.length > 0 && (
          <div
            id="file-mentions"
            role="listbox"
            aria-label={t("session.composer.projectFiles")}
            className="absolute bottom-full left-0 mb-2 w-full max-w-md overflow-hidden rounded-md border bg-popover p-1 text-popover-foreground shadow-md"
          >
            {mentions.map((path, index) => {
              const { name, folder } = splitPath(path);
              return (
                <div
                  key={path}
                  role="option"
                  aria-selected={index === Math.min(mentionIndex, mentions.length - 1)}
                  tabIndex={-1}
                  className="flex cursor-pointer items-baseline gap-2 rounded-sm px-2 py-1.5 text-sm aria-selected:bg-accent aria-selected:text-accent-foreground"
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => mention(path)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") mention(path);
                  }}
                >
                  <span className="font-mono">{name}</span>
                  {folder && (
                    <span className="min-w-0 truncate text-muted-foreground">{folder}</span>
                  )}
                </div>
              );
            })}
          </div>
        )}
        <InputGroup className={dragging ? "border-ring ring-3 ring-ring/50" : undefined}>
          {attached.images.length > 0 && (
            <InputGroupAddon align="block-start">
              <PendingImageChips images={attached.images} onRemove={attached.remove} />
            </InputGroupAddon>
          )}
          <InputGroupTextarea
            ref={input}
            placeholder={t("session.composer.askIngeniousToDoSomething")}
            className="p-3.5"
            value={value}
            onChange={(event) => {
              setValue(event.target.value);
              setCaret(event.target.selectionStart);
              setMentionIndex(0);
              setCommandIndex(0);
              setNotice(null);
            }}
            onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
            onPaste={(event) => {
              const pasted = [...event.clipboardData.files];
              if (pasted.length === 0) return;
              event.preventDefault();
              attached.add(pasted);
            }}
            aria-controls={
              mentions.length > 0
                ? "file-mentions"
                : commands.length > 0
                  ? "slash-commands"
                  : undefined
            }
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "p") {
                event.preventDefault();
                openSearch();
                return;
              }
              if (mentions.length > 0) {
                const active = Math.min(mentionIndex, mentions.length - 1);
                if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                  event.preventDefault();
                  const step = event.key === "ArrowDown" ? 1 : -1;
                  setMentionIndex((active + step + mentions.length) % mentions.length);
                  return;
                }
                if (event.key === "Enter" || (event.key === "Tab" && !event.shiftKey)) {
                  event.preventDefault();
                  mention(mentions[active]);
                  return;
                }
                if (event.key === "Escape") {
                  event.preventDefault();
                  setDismissedMention(mentionKey);
                  return;
                }
              }
              if (commands.length > 0 && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
                event.preventDefault();
                const step = event.key === "ArrowDown" ? 1 : -1;
                setCommandIndex((activeCommand + step + commands.length) % commands.length);
              } else if (event.key === "Escape" && commands.length > 0) {
                event.preventDefault();
                setDismissedFor(value);
              } else if (event.key === "Tab" && !event.shiftKey && commands.length > 0) {
                event.preventDefault();
                completeSelected();
              } else if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                const selected = commands[activeCommand];
                if (selected) choose(selected);
                else handleSubmit();
              }
            }}
          />
          <InputGroupAddon align="block-end">
            <InputGroupButton
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("session.composer.attachImages")}
              title={t("session.composer.attachImages")}
              onClick={() => fileInput.current?.click()}
            >
              <ImagePlusIcon />
            </InputGroupButton>
            {startControls}
            {quickAnswer && (
              <TooltipProvider>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <InputGroupButton
                      type="button"
                      variant={quick ? "secondary" : "ghost"}
                      aria-label={t("session.composer.quickAnswer")}
                      aria-pressed={quick}
                      onClick={() => setQuick((on) => !on)}
                    >
                      <ZapIcon />
                      <span className="hidden sm:inline">{t("session.composer.quickAnswer")}</span>
                    </InputGroupButton>
                  </TooltipTrigger>
                  <TooltipContent>{t("session.composer.replyFastWithNoTools")}</TooltipContent>
                </Tooltip>
              </TooltipProvider>
            )}
            <div className="ml-auto flex min-w-0 items-center gap-2">
              {endControls}
              {busy && onStop && (
                <InputGroupButton
                  type="button"
                  size="icon-sm"
                  variant="outline"
                  aria-label={t("session.composer.stopTheAgent")}
                  onClick={onStop}
                >
                  <SquareIcon />
                </InputGroupButton>
              )}
              <InputGroupButton
                type="submit"
                size="icon-sm"
                variant="default"
                aria-label={t("session.composer.sendMessage")}
                disabled={!canSend}
              >
                <ArrowUpIcon />
              </InputGroupButton>
            </div>
          </InputGroupAddon>
        </InputGroup>
      </form>
    </>
  );
}
