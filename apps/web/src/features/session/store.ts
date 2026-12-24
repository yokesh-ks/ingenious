import type { SessionEnvelope } from "@/protocol";

/** Events per page when opening a session or loading older ones; the host's largest page. */
export const PAGE_SIZE = 500;

export type Merged =
  { type: "nothing" } | { type: "appended"; from: number } | { type: "inserted" };

/**
 * A session's events in log order, with no repeats. New events usually land at
 * the end; an older page or a catch-up that overlaps lands in the middle, and
 * then the timeline is rebuilt.
 */
export class EventStore {
  events: SessionEnvelope[] = [];

  merge(incoming: SessionEnvelope[]): Merged {
    const seen = new Set(this.events.map((e) => e.seq));
    const fresh = incoming.filter((e) => !seen.has(e.seq)).toSorted((a, b) => a.seq - b.seq);
    if (fresh.length === 0) return { type: "nothing" };
    const last = this.events.at(-1)?.seq ?? -1;
    const first = fresh[0]?.seq ?? 0;
    if (first > last) {
      const from = this.events.length;
      this.events.push(...fresh);
      return { type: "appended", from };
    }
    this.events = [...this.events, ...fresh].toSorted((a, b) => a.seq - b.seq);
    return { type: "inserted" };
  }

  get firstSeq(): number | null {
    return this.events[0]?.seq ?? null;
  }

  get lastSeq(): number {
    return this.events.at(-1)?.seq ?? 0;
  }
}

/** A full page starts at the first message the user typed, so no turn shows half its events. */
export function startAtTurn(page: SessionEnvelope[]): SessionEnvelope[] {
  const start = page.findIndex((e) => e.type === "user_message" && e.source !== "steering");
  return start > 0 ? page.slice(start) : page;
}
