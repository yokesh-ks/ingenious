/** What decides whether a command applies to the session right now. */
export interface CommandContext {
  /** A turn is running: a message sent now would steer it. */
  busy: boolean;
  /** The web UI can open the session's model list. */
  canChooseModel: boolean;
  /** False when the project is known not to be a git repository. */
  gitRepository?: boolean;
  /** The web UI can export the session's transcript. */
  canExport?: boolean;
  /** The web UI can compact the session. */
  canCompact?: boolean;
  /** The web UI can undo the last message. */
  canUndo?: boolean;
  /** Why the last message cannot be undone now; `null` when it can. */
  undoBlocked?: string | null;
}

/** A command typed in the composer. */
export interface SlashCommand {
  name: string;
  description: string;
  /** `agent`: sent to the server, which expands it into the prompt of a
   * new turn. `app`: the web UI runs it itself and sends nothing. `skill`:
   * an installed skill, sent with the message that follows it. */
  runs: "agent" | "app" | "skill";
  /** Why the command does not apply now, or `null` when it does. */
  unavailable: (context: CommandContext) => string | null;
}

const BUSY = "Not while a turn is running";

/** Sent during a turn, an agent command would only steer it as plain text. */
function idleOnly({ busy }: CommandContext): string | null {
  return busy ? BUSY : null;
}

export const SLASH_COMMANDS: SlashCommand[] = [
  {
    name: "init",
    description: "Generate an AGENTS.md for this project",
    runs: "agent",
    unavailable: idleOnly,
  },
  {
    name: "review",
    description: "Review uncommitted changes, or a commit or branch named after it",
    runs: "agent",
    unavailable: (context) => {
      if (context.gitRepository === false) return "Needs a git repository";
      return idleOnly(context);
    },
  },
  {
    name: "export",
    description: "Export this session's transcript as JSON",
    runs: "app",
    // A running session exports what it has logged so far.
    unavailable: ({ canExport }) => (canExport ? null : "Not available here"),
  },
  {
    name: "model",
    description: "Choose the model for this session",
    runs: "app",
    unavailable: ({ busy, canChooseModel }) => {
      if (!canChooseModel) return "Not available here";
      return busy ? BUSY : null;
    },
  },
  {
    name: "compact",
    description: "Summarise the conversation so far to shrink its context",
    runs: "app",
    unavailable: (context) => (context.canCompact ? idleOnly(context) : "Not available here"),
  },
  {
    name: "search",
    description: "Search the project's files and your sessions (Ctrl+P or ⌘P)",
    runs: "app",
    // The composer itself opens the search, during a turn too.
    unavailable: () => null,
  },
  {
    name: "undo",
    description: "Undo your last message, so the next one starts from before it",
    runs: "app",
    unavailable: ({ canUndo, undoBlocked }) =>
      canUndo ? (undoBlocked ?? null) : "Not available here",
  },
];

/**
 * The session's skills as commands, after the built-in ones (PRD §6.1
 * Skills). A skill named like a built-in command is left out, since the
 * command wins.
 */
export function skillCommands(skills: { name: string; description: string }[]): SlashCommand[] {
  return skills
    .filter((skill) => !SLASH_COMMANDS.some((command) => command.name === skill.name))
    .map((skill) => ({
      name: skill.name,
      description: skill.description,
      runs: "skill",
      unavailable: idleOnly,
    }));
}

/** The command `text` runs, with or without arguments, or `null` when it
 * names no known command. `extra` adds commands such as skills. */
export function findSlashCommand(text: string, extra: SlashCommand[] = []): SlashCommand | null {
  const match = /^\/(\S+)(\s|$)/.exec(text.trim());
  if (!match) return null;
  return [...SLASH_COMMANDS, ...extra].find((command) => command.name === match[1]) ?? null;
}

/**
 * The commands `text` could be the start of: it must begin with `/` and
 * hold no arguments yet. `extra` adds commands such as skills.
 */
export function matchSlashCommands(text: string, extra: SlashCommand[] = []): SlashCommand[] {
  const match = /^\/(\S*)$/.exec(text);
  if (!match) return [];
  const typed = match[1].toLowerCase();
  return [...SLASH_COMMANDS, ...extra].filter((command) => command.name.startsWith(typed));
}
