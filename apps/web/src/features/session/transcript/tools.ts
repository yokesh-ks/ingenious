import {
  BookOpen,
  FilePen,
  FilePlus,
  FileText,
  FolderTree,
  Globe,
  type LucideIcon,
  ListChecks,
  MessageCircleQuestion,
  Search,
  Sparkles,
  SquareTerminal,
  Users,
  Wrench,
} from "lucide-react";
import { type MessageKey, t } from "@/i18n";
import type { JsonValue } from "@/protocol";

export type ToolKind =
  | "read"
  | "write"
  | "edit"
  | "list"
  | "search"
  | "fetch"
  | "bash"
  | "plan"
  | "question"
  | "skill"
  | "helper"
  | "other";

/** What a tool does, by its name; old names map to the same kinds. */
export function toolKind(name: string): ToolKind {
  switch (name) {
    case "read":
    case "read_file":
      return "read";
    case "write":
      return "write";
    case "edit":
    case "edit_file":
      return "edit";
    case "list_directory":
      return "list";
    case "glob":
    case "grep":
      return "search";
    case "web_fetch":
    case "browser_open":
    case "browser_state":
    case "browser_close":
    case "browser_screenshot":
      return "fetch";
    case "bash":
    case "run_shell":
      return "bash";
    case "todo_write":
      return "plan";
    case "ask_user_question":
      return "question";
    case "skill_load":
    case "skill_save":
      return "skill";
    case "subagent":
      return "helper";
    default:
      return "other";
  }
}

export const TOOL_ICONS: Record<ToolKind, LucideIcon> = {
  read: FileText,
  write: FilePlus,
  edit: FilePen,
  list: FolderTree,
  search: Search,
  fetch: Globe,
  bash: SquareTerminal,
  plan: ListChecks,
  question: MessageCircleQuestion,
  skill: Sparkles,
  helper: Users,
  other: Wrench,
};

const NAMES: Record<string, MessageKey> = {
  bash: "web.tool.bash",
  run_shell: "web.tool.bash",
  read: "web.tool.read",
  read_file: "web.tool.read",
  write: "web.tool.write",
  edit: "web.tool.edit",
  edit_file: "web.tool.edit",
  glob: "web.tool.glob",
  grep: "web.tool.grep",
  list_directory: "web.tool.list",
  web_fetch: "web.tool.webFetch",
  browser_open: "web.tool.browserOpen",
  browser_state: "web.tool.browserState",
  browser_close: "web.tool.browserClose",
  browser_screenshot: "web.tool.browserScreenshot",
  todo_write: "web.tool.todo",
  ask_user_question: "web.tool.question",
  present_files: "web.tool.presentFiles",
  preview_open: "web.tool.openPreview",
  publish_artifact: "chat.toolName.publishArtifact",
  subagent: "web.tool.helper",
  skill_load: "web.tool.loadSkill",
  skill_save: "web.tool.saveSkill",
};

/** A tool's name as a row shows it; unknown tools keep their own name. */
export function toolName(name: string): string {
  const key = NAMES[name];
  return key ? t(key) : name;
}

const DETAIL_KEYS = [
  "title",
  "description",
  "objective",
  "task",
  "name",
  "question",
  "prompt",
  "message",
  "command",
  "cmd",
  "query",
  "pattern",
  "url",
  "file_path",
  "path",
  "target",
  "action",
  "status",
];

/** The detail a row shows after the tool's name: the first useful argument; a path shows its last part. */
export function toolDetail(args: JsonValue): { detail: string; full: string | null } {
  if (!args || typeof args !== "object" || Array.isArray(args)) return { detail: "", full: null };
  for (const key of DETAIL_KEYS) {
    const value = args[key];
    if (typeof value !== "string" || !value.trim()) continue;
    if (key === "file_path" || key === "path") {
      const name = value.replace(/\/+$/, "").split("/").at(-1) || value;
      return { detail: name, full: value };
    }
    return { detail: firstLine(value), full: null };
  }
  return { detail: "", full: null };
}

export function firstLine(text: string): string {
  return text.trimStart().split("\n")[0] ?? "";
}

export const ReasoningIcon = BookOpen;
