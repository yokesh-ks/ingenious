/**
 * A session's timeline, built from its events. The state holds facts only;
 * notices are put into words where they are shown, so switching language
 * needs no rebuild. Ported from the Dioxus app's session state.
 */
import type {
  ApprovalDecision,
  ApprovalKind,
  ApprovalMode,
  FileChange,
  ImageInfo,
  JsonValue,
  OutputStream,
  PackageWarning,
  Question,
  QuestionAnswer,
  SearchMode,
  SessionEnvelope,
  SkillSource,
  TodoItem,
  Usage,
  WorkMode,
} from "@/protocol";

/** Shell lines kept per tool call, so long output stays fast to render. */
export const MAX_SHELL_LINES = 1000;

export type ToolStatus = "running" | "done" | "error" | "stopped";

export type OutputLine = { stream: OutputStream; text: string };

export type Approval = {
  kind: ApprovalKind;
  command: string | null;
  path: string | null;
  diff: string | null;
  skillFolders: SkillSource[];
  skillUpdate: boolean;
  packageWarnings: PackageWarning[];
  /** Null while it waits. */
  decision: ApprovalDecision | null;
};

export type QuestionCard = {
  questions: Question[];
  answers: QuestionAnswer[] | null;
  status: "pending" | "answered" | "cancelled";
};

export type HelperCall = {
  callId: string;
  name: string;
  args: JsonValue;
  status: ToolStatus;
  output: string | null;
};

export type ToolItem = {
  kind: "tool";
  id: string;
  callId: string;
  name: string;
  args: JsonValue;
  status: ToolStatus;
  output: string | null;
  /** The newest lines a shell command streamed, oldest first. */
  lines: OutputLine[];
  /** Earlier lines dropped to keep at most MAX_SHELL_LINES. */
  hiddenLines: number;
  exitCode: number | null;
  approval: Approval | null;
  meta: JsonValue | null;
  question: QuestionCard | null;
  todos: TodoItem[] | null;
  helper: { name: string; calls: HelperCall[] } | null;
};

export type Notice =
  | { type: "reverted"; count: number }
  | { type: "compacted"; nearLimit: boolean; saved: [number, number] | null }
  | { type: "interrupted" }
  | { type: "approval-mode"; mode: ApprovalMode }
  | { type: "work-mode"; mode: WorkMode }
  | { type: "checkpoint"; number: number; label: string }
  | { type: "checkpoint-restored"; number: number; saved: number };

export type SessionItem =
  | {
      kind: "message";
      id: string;
      role: "user" | "assistant";
      text: string;
      /** Typed while a turn ran. */
      steering: boolean;
      images: ImageInfo[];
      /** When it was logged, in ms since the epoch, if known. */
      at: number | null;
    }
  | { kind: "reasoning"; id: string; text: string }
  | {
      kind: "context";
      id: string;
      context: { type: "system-prompt"; files: string[]; skills: boolean } | { type: "compaction" };
      text: string;
    }
  | ToolItem
  | { kind: "notice"; id: string; notice: Notice };

export type Turn = {
  turn: number;
  /** Index in `items` of the turn's first item. */
  start: number;
  startedAt: number | null;
  endedAt: number | null;
  status: "running" | "completed" | "failed" | "stopped";
  failure: { code: string | null; message: string } | null;
  steps: number;
  usage: Usage | null;
  agent: string | null;
  searchMode: SearchMode | null;
};

export type SessionState = {
  items: SessionItem[];
  running: boolean;
  /** Why the last turn failed, or a local error such as a failed send. */
  error: string | null;
  /** Id of the item the running turn streams into. */
  streaming: string | null;
  /** Files the agent changed, in the order it first edited them. */
  changedFiles: FileChange[];
  turns: Turn[];
  /** Prompt size of the latest request, and the model's window when known. */
  context: { tokens: number; window: number | null };
  workMode: WorkMode | null;
  /** The log number of each message typed to start a turn, by item id. */
  userSeqs: Record<string, number>;
  /** Place in line for a local model while waiting behind another. */
  queued: number | null;
  /** Questions suggested after the last answer, until the next turn. */
  followUps: string[];
  /** The newest event seen, for catching up after a reconnect. */
  lastSeq: number;
  /** The oldest event held, for loading earlier pages. */
  firstSeq: number | null;
  /** What the agent's browser is doing: its tool calls still running, and whether the user holds it. */
  browser: { running: string[]; controlled: boolean };
};

export const emptySession: SessionState = {
  items: [],
  running: false,
  error: null,
  streaming: null,
  changedFiles: [],
  turns: [],
  context: { tokens: 0, window: null },
  workMode: null,
  userSeqs: {},
  queued: null,
  followUps: [],
  lastSeq: 0,
  firstSeq: null,
  browser: { running: [], controlled: false },
};

export type SessionAction =
  | { kind: "events"; events: SessionEnvelope[] }
  /** Rebuild from these events, keeping the changed files (older events cannot change them). */
  | { kind: "reset"; events: SessionEnvelope[] }
  /** The session's changed files as the host lists them. */
  | { kind: "changes"; files: FileChange[] }
  | { kind: "sent" }
  | { kind: "local-error"; message: string };

export function sessionReducer(state: SessionState, action: SessionAction): SessionState {
  switch (action.kind) {
    case "sent":
      return { ...state, running: true, error: null, followUps: [] };
    case "local-error":
      return { ...state, running: false, error: action.message, streaming: null };
    case "changes":
      return { ...state, changedFiles: action.files };
    case "events":
      return applyEvents(state, action.events);
    case "reset":
      return { ...applyEvents(emptySession, action.events), changedFiles: state.changedFiles };
  }
}

/**
 * Applies events to one copy of the state: the timeline is copied once per
 * batch, so a long backlog loads in linear time, and untouched items keep
 * their identity so the view skips them. The caller passes each event once.
 */
function applyEvents(state: SessionState, events: SessionEnvelope[]): SessionState {
  const draft: SessionState = {
    ...state,
    items: state.items.slice(),
    turns: state.turns.slice(),
    userSeqs: { ...state.userSeqs },
  };
  let changed = false;
  for (const event of events) {
    draft.lastSeq = Math.max(draft.lastSeq, event.seq);
    if (event.seq > 0) draft.firstSeq = Math.min(draft.firstSeq ?? event.seq, event.seq);
    changed = applyEvent(draft, event) || changed;
  }
  return changed || draft.lastSeq !== state.lastSeq ? draft : state;
}

const nextId = (draft: SessionState) => `i${draft.items.length}`;
const loggedAt = (event: SessionEnvelope) => (event.ts > 0 ? event.ts : null);

/** Folds an event into what the agent's browser is doing. */
function applyBrowser(draft: SessionState, event: SessionEnvelope) {
  const { running, controlled } = draft.browser;
  if (event.type === "tool_call" && event.name.startsWith("browser_")) {
    draft.browser = { controlled, running: [...running, event.call_id] };
  } else if (event.type === "tool_result" && running.includes(event.call_id)) {
    draft.browser = { controlled, running: running.filter((id) => id !== event.call_id) };
  } else if (event.type === "turn_ended" && running.length > 0) {
    draft.browser = { controlled, running: [] };
  } else if (event.type === "browser_control_taken") {
    draft.browser = { running, controlled: true };
  } else if (event.type === "browser_control_returned") {
    draft.browser = { running, controlled: false };
  }
}

function applyEvent(draft: SessionState, event: SessionEnvelope): boolean {
  const items = draft.items;
  applyBrowser(draft, event);
  switch (event.type) {
    case "model_queued":
      draft.queued = event.position ?? null;
      return true;
    case "user_message": {
      const id = nextId(draft);
      if (event.source !== "steering" && event.seq > 0) draft.userSeqs[id] = event.seq;
      items.push({
        kind: "message",
        id,
        role: "user",
        text: event.text,
        steering: event.source === "steering",
        images: event.images ?? [],
        at: loggedAt(event),
      });
      draft.streaming = null;
      return true;
    }
    case "turn_started":
      draft.running = true;
      draft.queued = null;
      draft.streaming = null;
      draft.followUps = [];
      draft.turns.push({
        turn: event.turn,
        start: items.length,
        startedAt: loggedAt(event),
        endedAt: null,
        status: "running",
        failure: null,
        steps: 0,
        usage: null,
        agent: event.agent ?? null,
        searchMode: event.search_mode ?? null,
      });
      return true;
    case "step_ended": {
      const last = draft.turns.at(-1);
      if (!last) return false;
      const usage = event.usage ?? null;
      draft.turns[draft.turns.length - 1] = {
        ...last,
        steps: last.steps + 1,
        usage: usage ? addUsage(last.usage, usage) : last.usage,
      };
      if (usage) {
        draft.context = {
          ...draft.context,
          tokens: usage.input + usage.cache_read + usage.cache_write,
        };
      }
      return true;
    }
    case "request_context":
      draft.context = { ...draft.context, window: event.context_window ?? null };
      return true;
    case "system_prompt":
      items.push({
        kind: "context",
        id: nextId(draft),
        context: { type: "system-prompt", ...instructionFiles(event.text) },
        text: event.text,
      });
      draft.streaming = null;
      return true;
    case "output":
      return stream(draft, "message", event.chunk);
    case "reasoning_delta":
      return stream(draft, "reasoning", event.chunk);
    case "tool_call":
      draft.streaming = null;
      items.push({
        kind: "tool",
        id: nextId(draft),
        callId: event.call_id,
        name: event.name,
        args: event.args,
        status: "running",
        output: null,
        lines: [],
        hiddenLines: 0,
        exitCode: null,
        approval: null,
        meta: null,
        question: null,
        todos: null,
        helper: null,
      });
      return true;
    case "approval_requested":
      return updateTool(items, event.call_id, (tool) => ({
        ...tool,
        approval: {
          kind: event.kind,
          command: event.command ?? null,
          path: event.path ?? null,
          diff: event.diff ?? null,
          skillFolders: event.skill_folders ?? [],
          skillUpdate: Boolean(event.skill_update),
          packageWarnings: event.package_warnings ?? [],
          decision: null,
        },
      }));
    case "approval_resolved":
      return updateTool(items, event.call_id, (tool) =>
        tool.approval
          ? { ...tool, approval: { ...tool.approval, decision: event.decision } }
          : null,
      );
    case "question_asked":
      return updateTool(items, event.call_id, (tool) => ({
        ...tool,
        question: { questions: event.questions, answers: null, status: "pending" },
      }));
    case "question_answered":
      return updateTool(items, event.call_id, (tool) =>
        tool.question
          ? {
              ...tool,
              question: {
                ...tool.question,
                answers: event.answers ?? null,
                status: event.answers ? "answered" : "cancelled",
              },
            }
          : null,
      );
    case "todos_updated":
      return updateTool(items, event.call_id, (tool) => ({ ...tool, todos: event.todos }));
    case "tool_output":
      return updateTool(items, event.call_id, (tool) => {
        const full = tool.lines.length >= MAX_SHELL_LINES;
        const lines = full ? tool.lines.slice(1) : tool.lines.slice();
        lines.push({ stream: event.stream, text: event.text });
        return { ...tool, lines, hiddenLines: tool.hiddenLines + (full ? 1 : 0) };
      });
    case "tool_result":
      return updateTool(items, event.call_id, (tool) => {
        const named = helperName(event.meta ?? null);
        return {
          ...tool,
          status: event.is_error ? "error" : "done",
          output: event.output,
          exitCode: event.exit_code ?? null,
          meta: event.meta ?? null,
          helper: named ? { name: named, calls: tool.helper?.calls ?? [] } : tool.helper,
        };
      });
    case "helper_tool_call":
      return updateTool(items, event.helper_call_id, (tool) => ({
        ...tool,
        helper: {
          name: event.helper,
          calls: [
            ...(tool.helper?.calls ?? []),
            {
              callId: event.call_id,
              name: event.name,
              args: event.args,
              status: "running",
              output: null,
            },
          ],
        },
      }));
    case "helper_tool_result":
      return updateTool(items, event.helper_call_id, (tool) =>
        tool.helper
          ? {
              ...tool,
              helper: {
                ...tool.helper,
                calls: tool.helper.calls.map((call) =>
                  call.callId === event.call_id
                    ? { ...call, status: event.is_error ? "error" : "done", output: event.output }
                    : call,
                ),
              },
            }
          : null,
      );
    case "follow_ups":
      if (draft.turns.at(-1)?.turn !== event.turn) return false;
      draft.followUps = event.questions;
      return true;
    case "changes_reverted":
      draft.changedFiles = [];
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: { type: "reverted", count: event.paths.length },
      });
      return true;
    case "compacted": {
      const before = event.tokens_before ?? null;
      const after = event.tokens_after ?? null;
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: {
          type: "compacted",
          nearLimit: event.trigger === "auto",
          saved: before !== null && after !== null ? [before, after] : null,
        },
      });
      items.push({
        kind: "context",
        id: nextId(draft),
        context: { type: "compaction" },
        text: event.summary,
      });
      draft.streaming = null;
      return true;
    }
    case "message_undone":
      undoLastMessage(draft);
      return true;
    case "approval_mode_changed":
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: { type: "approval-mode", mode: event.mode },
      });
      return true;
    case "work_mode_changed":
      draft.workMode = event.mode;
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: { type: "work-mode", mode: event.mode },
      });
      return true;
    case "checkpoint_restored":
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: { type: "checkpoint-restored", number: event.number, saved: event.saved },
      });
      return true;
    case "checkpoint_created":
      items.push({
        kind: "notice",
        id: nextId(draft),
        notice: {
          type: "checkpoint",
          number: event.checkpoint.number,
          label: event.checkpoint.label,
        },
      });
      return true;
    case "file_changed":
      draft.changedFiles = upsertChange(draft.changedFiles, event);
      return true;
    case "turn_ended":
      if (event.reason.kind === "completed") {
        closeTurn(draft, "completed", event);
        endTurn(draft);
      } else if (event.reason.kind === "interrupted") {
        closeTurn(draft, "stopped", event);
        interruptTurn(draft);
      } else {
        closeTurn(draft, "failed", event, {
          code: event.reason.code,
          message: event.reason.message,
        });
        failTurn(draft, event.reason.message);
      }
      return true;
    case "done":
      closeTurn(draft, "completed", event);
      endTurn(draft);
      return true;
    case "interrupted":
      closeTurn(draft, "stopped", event);
      interruptTurn(draft);
      return true;
    case "error":
      closeTurn(draft, "failed", event, { code: null, message: event.message });
      failTurn(draft, event.message);
      return true;
    default:
      return false;
  }
}

function stream(draft: SessionState, kind: "message" | "reasoning", chunk: string): boolean {
  const items = draft.items;
  const last = items.at(-1);
  if (draft.streaming && last?.id === draft.streaming) {
    if (kind === "reasoning" && last.kind === "reasoning") {
      items[items.length - 1] = { ...last, text: last.text + chunk };
      return true;
    }
    if (kind === "message" && last.kind === "message" && last.role === "assistant") {
      items[items.length - 1] = { ...last, text: last.text + chunk };
      return true;
    }
  }
  const id = nextId(draft);
  items.push(
    kind === "reasoning"
      ? { kind: "reasoning", id, text: chunk }
      : {
          kind: "message",
          id,
          role: "assistant",
          text: chunk,
          steering: false,
          images: [],
          at: null,
        },
  );
  draft.streaming = id;
  return true;
}

/** Replaces the newest tool call `callId` with `change(tool)`; null changes nothing. */
function updateTool(
  items: SessionItem[],
  callId: string,
  change: (tool: ToolItem) => ToolItem | null,
): boolean {
  for (let i = items.length - 1; i >= 0; i--) {
    const item = items[i];
    if (item?.kind === "tool" && item.callId === callId) {
      const next = change(item);
      if (!next) return false;
      items[i] = next;
      return true;
    }
  }
  return false;
}

function undoLastMessage(draft: SessionState) {
  const items = draft.items;
  let cut = 0;
  for (let i = items.length - 1; i >= 0; i--) {
    const item = items[i];
    if (item?.kind === "message" && item.role === "user" && !item.steering) {
      cut = i;
      break;
    }
  }
  items.length = cut;
  for (const id of Object.keys(draft.userSeqs)) {
    if (Number(id.slice(1)) >= cut) delete draft.userSeqs[id];
  }
  draft.turns = draft.turns.filter((turn) => turn.start < cut);
  draft.running = false;
  draft.error = null;
  draft.streaming = null;
}

function closeTurn(
  draft: SessionState,
  status: Turn["status"],
  event: SessionEnvelope,
  failure: Turn["failure"] = null,
) {
  const last = draft.turns.at(-1);
  if (last?.status !== "running") return;
  draft.turns[draft.turns.length - 1] = { ...last, status, endedAt: loggedAt(event), failure };
}

function endTurn(draft: SessionState) {
  draft.running = false;
  draft.queued = null;
  draft.streaming = null;
  // A question still waiting when the turn ends can no longer be answered.
  const items = draft.items;
  for (let i = items.length - 1; i >= 0; i--) {
    const item = items[i];
    if (item?.kind === "message" && item.role === "user" && !item.steering) break;
    if (item?.kind === "tool" && item.question?.status === "pending") {
      items[i] = { ...item, question: { ...item.question, status: "cancelled" } };
    }
  }
}

function interruptTurn(draft: SessionState) {
  const items = draft.items;
  for (const [i, item] of items.entries()) {
    if (item.kind === "tool" && item.status === "running")
      items[i] = { ...item, status: "stopped" };
  }
  items.push({ kind: "notice", id: nextId(draft), notice: { type: "interrupted" } });
  endTurn(draft);
}

function failTurn(draft: SessionState, message: string) {
  draft.error = message;
  endTurn(draft);
}

function addUsage(sum: Usage | null, add: Usage): Usage {
  if (!sum) return add;
  return {
    input: sum.input + add.input,
    output: sum.output + add.output,
    cache_read: sum.cache_read + add.cache_read,
    cache_write: sum.cache_write + add.cache_write,
  };
}

/** The instruction files a system prompt holds, and whether it lists skills. */
export function instructionFiles(text: string): { files: string[]; skills: boolean } {
  const files = [...text.matchAll(/<project_instructions path="([^"]+)">/g)].flatMap((m) =>
    m[1] ? [m[1]] : [],
  );
  return { files, skills: text.includes("<available_skills>") };
}

function helperName(meta: JsonValue): string | null {
  if (!meta || typeof meta !== "object" || Array.isArray(meta)) return null;
  const name = meta.helper;
  return typeof name === "string" && name !== "" ? name : null;
}

function upsertChange(files: FileChange[], change: FileChange): FileChange[] {
  const next = {
    path: change.path,
    diff: change.diff,
    additions: change.additions,
    deletions: change.deletions,
  };
  // An edit that restores the original content leaves nothing to review.
  if (next.diff === "") return files.filter((f) => f.path !== next.path);
  const index = files.findIndex((f) => f.path === next.path);
  if (index === -1) return [...files, next];
  return files.map((f, i) => (i === index ? next : f));
}

/** The text of the last message typed to start a turn, if it carried no images: what a retry sends. */
export function lastPrompt(state: SessionState): string | null {
  const ids = Object.keys(state.userSeqs);
  const id = ids.at(-1);
  if (!id) return null;
  const item = state.items[Number(id.slice(1))];
  return item?.kind === "message" && item.images.length === 0 && item.text ? item.text : null;
}
