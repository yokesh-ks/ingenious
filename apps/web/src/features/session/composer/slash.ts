import { type MessageKey, t } from "@/i18n";
import type { Skill } from "@/protocol";

/**
 * A command typed after "/". `agent`: sent as text, which the host expands
 * into a new turn's prompt. `app`: the app runs it and sends nothing.
 * `skill`: an installed skill, sent with the message typed after it.
 */
export type SlashCommand = {
  name: string;
  description: string;
  runs: "agent" | "app" | "skill";
  /** Why it does not apply now, or null when it does. */
  unavailable: string | null;
};

const BUILT_IN: Array<{ name: string; runs: "agent" | "app"; key: MessageKey; idleOnly: boolean }> =
  [
    { name: "init", runs: "agent", key: "web.composer.command.init", idleOnly: true },
    { name: "review", runs: "agent", key: "web.composer.command.review", idleOnly: true },
    { name: "compact", runs: "app", key: "web.composer.command.compact", idleOnly: true },
    { name: "model", runs: "app", key: "web.composer.command.model", idleOnly: true },
  ];

/** The commands that match what follows the "/", built-in ones first; a skill named like one is left out. */
export function slashCommands(typed: string, busy: boolean, skills: Skill[]): SlashCommand[] {
  const busyReason = busy ? t("web.composer.command.busy") : null;
  const builtIn: SlashCommand[] = BUILT_IN.map((c) => ({
    name: c.name,
    description: t(c.key),
    runs: c.runs,
    unavailable: c.idleOnly ? busyReason : null,
  }));
  const fromSkills: SlashCommand[] = skills
    .filter((skill) => skill.enabled && !BUILT_IN.some((c) => c.name === skill.name))
    .map((skill) => ({
      name: skill.name,
      description: skill.description,
      runs: "skill",
      unavailable: busyReason,
    }));
  const query = typed.toLowerCase();
  return [...builtIn, ...fromSkills].filter((c) => c.name.toLowerCase().startsWith(query));
}

/** The command being typed: the text is "/" and a name with no space yet. */
export function typedCommand(text: string): string | null {
  const match = /^\/([\w.-]*)$/.exec(text);
  return match ? (match[1] ?? "") : null;
}
