/**
 * The kind of a recorded tool call, by its name. Sessions logged before the
 * tools were renamed (`read_file`, `edit_file`, `run_shell`) map to the same
 * kinds as the current names, so old sessions keep rendering.
 */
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
  | "other";

const KINDS: Record<string, ToolKind> = {
  read: "read",
  read_file: "read",
  write: "write",
  edit: "edit",
  edit_file: "edit",
  list_directory: "list",
  glob: "search",
  grep: "search",
  web_fetch: "fetch",
  browser_open: "fetch",
  browser_state: "fetch",
  browser_close: "fetch",
  browser_screenshot: "fetch",
  bash: "bash",
  run_shell: "bash",
  todo_write: "plan",
  ask_user_question: "question",
  skill_load: "skill",
};

export function toolKind(name: string): ToolKind {
  return KINDS[name] ?? "other";
}
