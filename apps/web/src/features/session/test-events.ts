import type { SessionEnvelope } from "@/protocol";

/** A session event for tests: `ev(seq, { type, ...fields })`. */
export function ev(seq: number, event: Record<string, unknown>): SessionEnvelope {
  return { seq, ts: 0, session_id: "s1", ...event } as unknown as SessionEnvelope;
}
