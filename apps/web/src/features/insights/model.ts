import type { JsonValue, SessionEnvelope, Usage } from "@/protocol";

const known = (ts: number) => (ts > 0 ? ts : null);

/** Text cut to one plain line for a list row. */
export function previewText(text: string, max = 240): string {
  const plain = text
    .split("\n")
    .filter((line) => !line.trimStart().startsWith("```"))
    .map((line) =>
      line
        .replace(/^\s*(#{1,6}\s+|[-*+]\s+|\d+\.\s+|>\s*)/, "")
        .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replaceAll("**", "")
        .replaceAll("__", "")
        .replaceAll("`", ""),
    )
    .join(" ")
    .replace(/\s+/g, " ")
    .trim();
  return plain.length > max ? `${plain.slice(0, max - 1).trimEnd()}…` : plain;
}

type Block =
  { kind: "thinking" | "text"; text: string } | { kind: "call"; name: string; input: string };

function blocksOf(content: JsonValue[]): Block[] {
  const out: Block[] = [];
  for (const raw of content) {
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) continue;
    const field = (key: string) => (typeof raw[key] === "string" ? (raw[key] as string) : "");
    switch (raw.type) {
      case "thinking":
      case "reasoning":
        out.push({ kind: "thinking", text: field("thinking") || field("text") });
        break;
      case "text":
        out.push({ kind: "text", text: field("text") });
        break;
      case "tool_use":
        out.push({ kind: "call", name: field("name"), input: JSON.stringify(raw.input ?? {}) });
        break;
    }
  }
  return out;
}

export type ToolState = "pending" | "completed" | "failed";

/** One thing that happened in a session, as the Trajectory tab lists it. */
export type TrajectoryRecord = {
  id: string;
  kind: "system" | "user" | "assistant" | "tool";
  turn: number | null;
  step: number | null;
  at: number | null;
  preview: string;
  /** Plain text for search. */
  text: string;
  durationMs: number | null;
  // Assistant replies.
  thinking?: string;
  answer?: string;
  calls?: Array<{ name: string; input: string }>;
  model?: string;
  usage?: Usage | null;
  firstTokenMs?: number | null;
  // Tool calls.
  tool?: { name: string; args: JsonValue; output: string | null; state: ToolState };
};

/** Folds a session's log into one record per prompt, message, reply and tool call, in log order. */
export function buildTrajectory(events: readonly SessionEnvelope[]): TrajectoryRecord[] {
  const records: TrajectoryRecord[] = [];
  const tools = new Map<string, TrajectoryRecord>();
  let turn: number | null = null;
  let step: number | null = null;
  let stepStart: number | null = null;
  let model = "";
  let systems = 0;
  let reply: TrajectoryRecord | null = null;
  for (const event of events) {
    const at = known(event.ts);
    switch (event.type) {
      case "session_started":
        model = `${event.provider} · ${event.model}`;
        break;
      case "model_changed":
        model = `${event.to.provider} · ${event.to.model}`;
        break;
      case "turn_started":
        turn = event.turn;
        step = null;
        break;
      case "step_started":
        step = event.step;
        stepStart = at;
        reply = null;
        break;
      case "system_prompt":
        systems += 1;
        records.push({
          id: `system:${event.seq}`,
          kind: "system",
          turn,
          step,
          at,
          preview: systems === 1 ? "initial" : "updated",
          text: event.text,
          durationMs: null,
        });
        break;
      case "user_message":
        records.push({
          id: `user:${event.seq}`,
          kind: "user",
          turn,
          step,
          at,
          preview: previewText(event.text),
          text: event.text,
          durationMs: null,
        });
        break;
      case "assistant_message": {
        const blocks = blocksOf(event.content);
        const answer = blocks.flatMap((b) => (b.kind === "text" ? [b.text] : [])).join("\n\n");
        const thinking = blocks
          .flatMap((b) => (b.kind === "thinking" ? [b.text] : []))
          .join("\n\n");
        const calls = blocks.flatMap((b) =>
          b.kind === "call" ? [{ name: b.name, input: b.input }] : [],
        );
        reply = {
          id: `assistant:${event.seq}`,
          kind: "assistant",
          turn: event.turn,
          step: event.step,
          at,
          preview: answer ? previewText(answer) : "",
          text: [thinking, answer, ...calls.map((c) => `${c.name} ${c.input}`)].join("\n"),
          durationMs: at !== null && stepStart !== null ? Math.max(0, at - stepStart) : null,
          thinking,
          answer,
          calls,
          model: event.model ? `${event.provider} · ${event.model}` : model,
          usage: event.usage,
          firstTokenMs: null,
        };
        records.push(reply);
        break;
      }
      case "step_ended":
        if (reply) {
          reply.usage = event.usage ?? reply.usage ?? null;
          reply.firstTokenMs = event.first_token_ms;
          if (event.first_token_ms !== null || event.generation_ms !== null) {
            reply.durationMs = (event.first_token_ms ?? 0) + (event.generation_ms ?? 0);
          }
        }
        break;
      case "tool_call": {
        const record: TrajectoryRecord = {
          id: `tool:${event.call_id}`,
          kind: "tool",
          turn: event.turn,
          step: event.step,
          at,
          preview: toolHint(event.name, event.args) ?? "",
          text: `${event.name} ${JSON.stringify(event.args)}`,
          durationMs: null,
          tool: { name: event.name, args: event.args, output: null, state: "pending" },
        };
        tools.set(event.call_id, record);
        records.push(record);
        break;
      }
      case "tool_result": {
        const record = tools.get(event.call_id);
        if (!record?.tool) break;
        record.tool = {
          ...record.tool,
          output: event.output,
          state: event.is_error ? "failed" : "completed",
        };
        record.text = `${record.text}\n${event.output}`;
        record.durationMs =
          event.started_at > 0 ? Math.max(0, event.ended_at - event.started_at) : null;
        break;
      }
    }
  }
  return records;
}

export function matches(record: TrajectoryRecord, query: string): boolean {
  const q = query.trim().toLowerCase();
  return (
    q === "" || record.text.toLowerCase().includes(q) || record.preview.toLowerCase().includes(q)
  );
}

function shortPath(value: string): string {
  const parts = value.split(/[/\\]/).filter(Boolean);
  return parts.length <= 2 ? value : parts.slice(-2).join("/");
}

function clip(value: string | undefined, max: number): string | null {
  const text = value?.replace(/\s+/g, " ").trim();
  if (!text) return null;
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`;
}

/** A tool call's target, short enough for a table cell. */
export function toolHint(name: string, args: JsonValue): string | null {
  const object = args && typeof args === "object" && !Array.isArray(args) ? args : {};
  const pick = (...keys: string[]) => {
    for (const key of keys) {
      const value = object[key];
      if (typeof value === "string" && value.trim()) return value.trim();
    }
    return undefined;
  };
  switch (name) {
    case "read":
    case "write":
    case "edit": {
      const path = pick("file_path", "path", "file");
      return clip(path ? shortPath(path) : undefined, 34);
    }
    case "grep":
    case "glob":
      return clip(pick("pattern"), 34);
    case "bash":
    case "shell":
      return clip(pick("command", "cmd"), 40);
    default:
      return clip(pick("query", "url", "path", "file_path", "name", "description", "command"), 34);
  }
}

// Statistics ---------------------------------------------------------------

export type ToolStat = {
  callId: string;
  name: string;
  hint: string | null;
  ms: number | null;
  isError: boolean;
  chars: number;
};

export type StepStat = {
  turn: number;
  step: number;
  startedAt: number | null;
  endedAt: number | null;
  firstTokenMs: number | null;
  generationMs: number | null;
  usage: Usage | null;
  tools: ToolStat[];
  answer: string | null;
};

export type TurnState = "running" | "completed" | "interrupted" | "failed";

export type TurnStat = {
  turn: number;
  state: TurnState;
  trigger: string | null;
  startedAt: number | null;
  endedAt: number | null;
  steps: StepStat[];
};

/** A session's turns, each with its steps and tool calls, from its log. */
export function buildStats(events: readonly SessionEnvelope[]): TurnStat[] {
  const turns: TurnStat[] = [];
  const calls = new Map<string, ToolStat>();
  let human: string | null = null;
  let current: TurnStat | null = null;
  let step: StepStat | null = null;
  const end = (event: SessionEnvelope, state: TurnState) => {
    step = null;
    if (!current) return;
    current.endedAt = known(event.ts);
    current.state = state;
    current = null;
  };
  for (const event of events) {
    switch (event.type) {
      case "user_message":
        if (event.source !== "steering") human = event.text;
        break;
      case "turn_started":
        current = {
          turn: event.turn,
          state: "running",
          trigger: human,
          startedAt: known(event.ts),
          endedAt: null,
          steps: [],
        };
        step = null;
        turns.push(current);
        break;
      case "step_started":
        if (!current) break;
        step = {
          turn: event.turn,
          step: event.step,
          startedAt: known(event.ts),
          endedAt: null,
          firstTokenMs: null,
          generationMs: null,
          usage: null,
          tools: [],
          answer: null,
        };
        current.steps.push(step);
        break;
      case "assistant_message": {
        if (!step) break;
        const text = blocksOf(event.content)
          .flatMap((b) => (b.kind === "text" ? [b.text] : []))
          .join("");
        if (text.trim()) step.answer = text;
        break;
      }
      case "tool_call": {
        if (!step) break;
        const call: ToolStat = {
          callId: event.call_id,
          name: event.name,
          hint: toolHint(event.name, event.args),
          ms: null,
          isError: false,
          chars: 0,
        };
        step.tools.push(call);
        calls.set(event.call_id, call);
        break;
      }
      case "tool_result": {
        const call = calls.get(event.call_id);
        if (!call) break;
        call.isError = event.is_error;
        call.chars = event.output.length;
        call.ms = event.started_at > 0 ? Math.max(0, event.ended_at - event.started_at) : null;
        break;
      }
      case "step_ended":
        if (step) {
          step.endedAt = known(event.ts);
          step.firstTokenMs = event.first_token_ms;
          step.generationMs = event.generation_ms;
          step.usage = event.usage;
        }
        step = null;
        break;
      case "turn_ended":
        end(
          event,
          event.reason.kind === "completed"
            ? "completed"
            : event.reason.kind === "interrupted"
              ? "interrupted"
              : "failed",
        );
        break;
      case "done":
        end(event, "completed");
        break;
      case "interrupted":
        end(event, "interrupted");
        break;
    }
  }
  return turns;
}

export const contextTokens = (usage: Usage) => usage.input + usage.cache_read + usage.cache_write;

/** Cache reads as a share of the prompt; null without prompt tokens. */
export function cacheHit(usage: Usage | null): number | null {
  if (!usage) return null;
  const prompt = contextTokens(usage);
  return prompt > 0 ? usage.cache_read / prompt : null;
}

export type Timing = {
  firstTokenMs: number | null;
  modelMs: number | null;
  toolMs: number | null;
  totalMs: number | null;
  /** Output tokens per second of generation. */
  tps: number | null;
};

const sum = (values: Array<number | null>) =>
  values.reduce<number | null>((acc, v) => (v === null ? acc : (acc ?? 0) + v), null);

export function stepTiming(step: StepStat): Timing {
  const modelMs = sum([step.firstTokenMs, step.generationMs]);
  return {
    firstTokenMs: step.firstTokenMs,
    modelMs,
    toolMs: sum(step.tools.map((t) => t.ms)),
    totalMs:
      step.startedAt !== null && step.endedAt !== null
        ? Math.max(0, step.endedAt - step.startedAt)
        : null,
    tps:
      step.usage && step.generationMs && step.usage.output > 0
        ? step.usage.output / (step.generationMs / 1000)
        : null,
  };
}

export type TurnTotals = Timing & { usage: Usage | null; tools: number; failed: number };

export function turnTotals(turn: TurnStat): TurnTotals {
  const timings = turn.steps.map(stepTiming);
  const usage = turn.steps.reduce<Usage | null>(
    (acc, s) =>
      s.usage
        ? {
            input: (acc?.input ?? 0) + s.usage.input,
            output: (acc?.output ?? 0) + s.usage.output,
            cache_read: (acc?.cache_read ?? 0) + s.usage.cache_read,
            cache_write: (acc?.cache_write ?? 0) + s.usage.cache_write,
          }
        : acc,
    null,
  );
  const generation = sum(turn.steps.map((s) => s.generationMs));
  return {
    firstTokenMs: timings[0]?.firstTokenMs ?? null,
    modelMs: sum(timings.map((t) => t.modelMs)),
    toolMs: sum(timings.map((t) => t.toolMs)),
    totalMs:
      turn.startedAt !== null && turn.endedAt !== null
        ? Math.max(0, turn.endedAt - turn.startedAt)
        : null,
    tps: usage && generation ? usage.output / (generation / 1000) : null,
    usage,
    tools: turn.steps.reduce((n, s) => n + s.tools.length, 0),
    failed: turn.steps.reduce((n, s) => n + s.tools.filter((t) => t.isError).length, 0),
  };
}

/** "850 ms", "4.2 s", "3 m 05 s". */
export function formatMs(
  ms: number | null,
  number: (v: number, digits?: number) => string,
): string {
  if (ms === null) return "—";
  if (ms < 1000) return `${number(Math.round(ms))} ms`;
  if (ms < 60_000) return `${number(ms / 1000, 1)} s`;
  const minutes = Math.floor(ms / 60_000);
  const seconds = Math.round((ms % 60_000) / 1000);
  return `${number(minutes)} m ${String(seconds).padStart(2, "0")} s`;
}

/** "980", "12.4k", "1.2M". */
export function formatTokens(
  tokens: number,
  number: (v: number, digits?: number) => string,
): string {
  if (tokens < 1000) return number(tokens);
  if (tokens < 1_000_000) return `${number(tokens / 1000, 1)}k`;
  return `${number(tokens / 1_000_000, 1)}M`;
}
