import { describe, expect, it } from "vitest";
import {
  findSlashCommand,
  matchSlashCommands,
  SLASH_COMMANDS,
  skillCommands,
} from "../slash-commands";

describe("matchSlashCommands", () => {
  it("lists every command for a bare slash", () => {
    expect(matchSlashCommands("/")).toEqual(SLASH_COMMANDS);
  });

  it("matches commands by prefix, ignoring case", () => {
    expect(matchSlashCommands("/IN").map((c) => c.name)).toEqual(["init"]);
  });

  it("offers /review for /re", () => {
    expect(matchSlashCommands("/re").map((c) => c.name)).toEqual(["review"]);
  });

  it("still matches a command typed in full", () => {
    expect(matchSlashCommands("/init").map((c) => c.name)).toEqual(["init"]);
  });

  it("matches nothing once arguments follow the command", () => {
    expect(matchSlashCommands("/init focus on tests")).toEqual([]);
  });

  it("matches nothing for text that does not start with a slash", () => {
    expect(matchSlashCommands("init")).toEqual([]);
    expect(matchSlashCommands("please /init")).toEqual([]);
    expect(matchSlashCommands("")).toEqual([]);
  });

  it("matches nothing for an unknown command", () => {
    expect(matchSlashCommands("/xyz")).toEqual([]);
  });
});

describe("findSlashCommand", () => {
  it("finds the command typed, with or without arguments", () => {
    expect(findSlashCommand("/model")?.name).toBe("model");
    expect(findSlashCommand("  /model  ")?.name).toBe("model");
    expect(findSlashCommand("/init focus on tests")?.name).toBe("init");
  });

  it("finds nothing for other text", () => {
    expect(findSlashCommand("/models")).toBeNull();
    expect(findSlashCommand("please /model")).toBeNull();
    expect(findSlashCommand("/")).toBeNull();
    expect(findSlashCommand("hello")).toBeNull();
  });
});

describe("command availability", () => {
  const command = (name: string) => {
    const found = SLASH_COMMANDS.find((c) => c.name === name);
    if (!found) throw new Error(`no /${name}`);
    return found;
  };
  const idle = {
    busy: false,
    canChooseModel: true,
    canExport: true,
    canCompact: true,
    canUndo: true,
    undoBlocked: null,
  };

  it("applies every command to an idle session that can choose its model", () => {
    for (const c of SLASH_COMMANDS) expect(c.unavailable(idle)).toBeNull();
  });

  it("holds back agent commands while a turn runs, since they would only steer it", () => {
    expect(command("init").unavailable({ ...idle, busy: true })).toMatch(/turn is running/i);
  });

  it("holds back /review outside a git repository", () => {
    expect(command("review").unavailable({ ...idle, gitRepository: false })).toMatch(/git/i);
    expect(command("review").unavailable({ ...idle, busy: true })).toMatch(/turn is running/i);
  });

  it("lets /export run during a turn, but only where it can export", () => {
    expect(command("export").unavailable({ ...idle, busy: true })).toBeNull();
    expect(command("export").unavailable({ ...idle, canExport: false })).not.toBeNull();
  });

  it("holds back /compact during a turn and where it cannot compact", () => {
    expect(command("compact").unavailable({ ...idle, busy: true })).toMatch(/turn is running/i);
    expect(command("compact").unavailable({ ...idle, canCompact: false })).not.toBeNull();
  });

  it("holds back /undo with the reason the last message cannot be undone", () => {
    const reason = "The agent already acted on this message: it changed files or ran commands";
    expect(command("undo").unavailable({ ...idle, undoBlocked: reason })).toBe(reason);
    expect(command("undo").unavailable({ ...idle, canUndo: false })).not.toBeNull();
  });

  it("holds back /model where the model cannot be chosen", () => {
    expect(command("model").unavailable({ ...idle, canChooseModel: false })).not.toBeNull();
  });
});

describe("skillCommands", () => {
  const skills = skillCommands([
    { name: "weekly-report", description: "Write the weekly report" },
    { name: "review", description: "A skill named like a built-in command" },
  ]);

  it("lists skills after the built-in commands, with their descriptions", () => {
    const listed = matchSlashCommands("/", skills);
    expect(listed.slice(0, SLASH_COMMANDS.length)).toEqual(SLASH_COMMANDS);
    expect(listed.slice(SLASH_COMMANDS.length).map((c) => [c.name, c.description, c.runs])).toEqual(
      [["weekly-report", "Write the weekly report", "skill"]],
    );
    expect(matchSlashCommands("/we", skills).map((c) => c.name)).toEqual(["weekly-report"]);
  });

  it("finds a skill with the words after it, and keeps a built-in command's name", () => {
    expect(findSlashCommand("/weekly-report for May", skills)?.runs).toBe("skill");
    expect(findSlashCommand("/review", skills)?.runs).toBe("agent");
    expect(findSlashCommand("/weekly-report")).toBeNull();
  });

  it("holds a skill back while a turn runs", () => {
    expect(skills[0].unavailable({ busy: true, canChooseModel: true })).toMatch(/turn is running/i);
  });
});
