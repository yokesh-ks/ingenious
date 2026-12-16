import type { SessionEnvelope } from "@/api/types";

/** Whether `name` is one of the agent's browser tools. */
export const isBrowserTool = (name: string) => name.startsWith("browser_");

/** What the agent's browser is doing, from a session's events. */
export interface BrowserActivity {
  /** A browser tool call is running. */
  using: boolean;
}

/** Folds a session's events into what its browser is doing now. */
export function browserActivity(events: SessionEnvelope[]): BrowserActivity {
  const running = new Set<string>();
  for (const event of events) {
    if (event.type === "tool_call" && isBrowserTool(event.name)) running.add(event.call_id);
    else if (event.type === "tool_result") running.delete(event.call_id);
    else if (event.type === "turn_ended") running.clear();
  }
  return { using: running.size > 0 };
}
