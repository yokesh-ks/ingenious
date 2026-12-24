import { CheckCircle2, Circle, CircleDot } from "lucide-react";
import { number, t } from "@/i18n";
import type { TodoItem } from "@/protocol";
import type { ToolItem } from "../reducer";
import { toolName } from "./tools";

/** A finished or running tool call's output: shell lines, the result text, a plan or a helper's calls. */
export function ToolBody({ tool }: { tool: ToolItem }) {
  return (
    <div className="flex flex-col gap-2">
      {tool.todos && <TodoList todos={tool.todos} />}
      {tool.helper && (
        <div className="flex flex-col gap-1 border-l border-line pl-3 text-sm">
          <p className="text-xs text-ink-muted">
            {t("chat.helperCalls.calls", { name: tool.helper.name })}
          </p>
          {tool.helper.calls.map((call) => (
            <p key={call.callId} className="truncate">
              <span className="font-medium">{toolName(call.name)}</span>
              {call.status === "running" && (
                <span className="ml-2 text-ink-muted">{t("chat.helperCalls.running")}</span>
              )}
            </p>
          ))}
        </div>
      )}
      {(tool.lines.length > 0 || tool.exitCode !== null) && <ShellOutput tool={tool} />}
      {tool.lines.length === 0 && !tool.todos && tool.output !== null && tool.output !== "" && (
        <pre className="max-h-72 overflow-auto rounded-md bg-surface-sunken px-2.5 py-1.5 font-mono text-xs whitespace-pre-wrap">
          {tool.output}
        </pre>
      )}
      {tool.status === "running" && tool.lines.length === 0 && !tool.helper && (
        <p className="text-sm text-ink-muted">{t("chat.toolBody.running")}</p>
      )}
    </div>
  );
}

function ShellOutput({ tool }: { tool: ToolItem }) {
  return (
    <div className="overflow-hidden rounded-md border border-line bg-surface-sunken">
      <pre className="max-h-72 overflow-auto px-2.5 py-1.5 font-mono text-xs">
        {tool.hiddenLines > 0 && (
          <span className="block text-ink-faint">
            {t("chat.bashCard.earlierLinesNotShown", { hiddenLines: number(tool.hiddenLines) })}
          </span>
        )}
        {tool.lines
          .map((line, n) => ({ line, key: tool.hiddenLines + n }))
          .map(({ line, key }) => (
            <span key={key} className={line.stream === "stderr" ? "block text-fault" : "block"}>
              {line.text}
            </span>
          ))}
        {tool.lines.length === 0 && tool.status !== "running" && (
          <span className="block text-ink-faint">{t("chat.bashCard.noOutput")}</span>
        )}
      </pre>
      {tool.exitCode !== null && tool.exitCode !== 0 && (
        <p className="border-t border-line px-2.5 py-1 text-xs text-fault">
          {t("chat.bashCard.exitCode", { exitCode: tool.exitCode })}
        </p>
      )}
    </div>
  );
}

function TodoList({ todos }: { todos: TodoItem[] }) {
  const done = todos.filter((todo) => todo.status === "completed").length;
  return (
    <div className="flex flex-col gap-1 text-sm">
      <p className="text-xs text-ink-muted">
        {t("chat.todoList.ofDone", { done: number(done), count: number(todos.length) })}
      </p>
      <ul className="flex flex-col gap-1">
        {todos
          .map((todo, n) => ({ todo, n }))
          .map(({ todo, n }) => {
            const Icon =
              todo.status === "completed"
                ? CheckCircle2
                : todo.status === "in_progress"
                  ? CircleDot
                  : Circle;
            const label =
              todo.status === "completed"
                ? t("chat.todoList.completed")
                : todo.status === "in_progress"
                  ? t("chat.todoList.inProgress")
                  : t("chat.todoList.pending");
            return (
              <li key={n} className="flex items-start gap-2">
                <Icon
                  aria-hidden
                  className={
                    todo.status === "completed"
                      ? "mt-0.5 size-4 text-done"
                      : todo.status === "in_progress"
                        ? "mt-0.5 size-4 text-live"
                        : "mt-0.5 size-4 text-ink-faint"
                  }
                />
                <span className="sr-only">{t("chat.todoList.statusLabel", { status: label })}</span>
                <span className={todo.status === "completed" ? "text-ink-muted line-through" : ""}>
                  {todo.content}
                </span>
              </li>
            );
          })}
      </ul>
    </div>
  );
}
