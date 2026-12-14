/** A command typed in the composer. The server expands it into a prompt,
 * except `/model`, which the web UI handles itself. */
export interface SlashCommand {
  name: string;
  description: string;
}

export const SLASH_COMMANDS: SlashCommand[] = [
  { name: "init", description: "Generate an AGENTS.md for this project" },
  { name: "model", description: "Choose the model for this session" },
];

/** Whether `text` runs `/model`, with or without arguments. */
export function isModelCommand(text: string): boolean {
  return /^\/model(\s|$)/.test(text.trim());
}

/**
 * The commands `text` could be the start of: it must begin with `/` and
 * hold no arguments yet.
 */
export function matchSlashCommands(text: string): SlashCommand[] {
  const match = /^\/(\S*)$/.exec(text);
  if (!match) return [];
  const typed = match[1].toLowerCase();
  return SLASH_COMMANDS.filter((command) => command.name.startsWith(typed));
}
