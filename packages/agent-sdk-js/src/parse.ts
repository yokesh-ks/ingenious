// Reads one event's JSON, as the `data` of a server-sent event.

import { type AgentEventEnvelope, EVENT_TYPES, SCHEMA } from "./events.js";
import { problem, type Schema } from "./validate.js";

/** The major protocol version this SDK reads. */
export const MAJOR_VERSION = "1";

/** Data the protocol does not allow, or a major version this SDK can't read. */
export class ProtocolError extends Error {
  constructor(
    message: string,
    /** True when the host speaks a major version this SDK can't read. */
    readonly version = false,
  ) {
    super(message);
    this.name = "ProtocolError";
  }
}

const KNOWN = new Set<string>(EVENT_TYPES);
const ENVELOPE: Schema = { required: SCHEMA.required, properties: SCHEMA.properties as Schema["properties"] };
const SHAPES = new Map<string, Schema>(
  (SCHEMA.oneOf as readonly (Schema & { title: string })[]).map((shape) => [shape.title, shape]),
);

/** An event this SDK doesn't know, which clients ignore (a later minor
 * version may add some). Its `seq` still counts for resuming. */
export interface UnknownEvent {
  type: string;
  seq?: number;
}

/**
 * Reads one event. Returns the event, or an {@link UnknownEvent} for a type
 * this version doesn't know. Fields it doesn't know are kept and ignored.
 * Throws {@link ProtocolError} for anything else.
 */
export function parseEvent(data: string): AgentEventEnvelope | UnknownEvent {
  let value: unknown;
  try {
    value = JSON.parse(data);
  } catch {
    throw new ProtocolError("the event is not JSON");
  }
  const object = value as Record<string, unknown>;
  const v = typeof object?.v === "string" ? object.v : undefined;
  if (v !== undefined && v.split(".")[0] !== MAJOR_VERSION) {
    throw new ProtocolError(`the host speaks protocol ${v}; this SDK reads ${MAJOR_VERSION}.x`, true);
  }
  // The envelope's own `v` is a const for this minor version; any minor
  // version of the same major is fine.
  const envelopeProblem = problem(ENVELOPE, { ...object, v: SCHEMA.properties.v.const });
  if (envelopeProblem) throw new ProtocolError(envelopeProblem);
  const type = object.type as string;
  if (!KNOWN.has(type)) return { type, seq: object.seq as number };
  const shapeProblem = problem(SHAPES.get(type) as Schema, object);
  if (shapeProblem) throw new ProtocolError(shapeProblem);
  return object as unknown as AgentEventEnvelope;
}

/** Whether a parsed event is one this SDK knows. */
export function isKnown(event: AgentEventEnvelope | UnknownEvent): event is AgentEventEnvelope {
  return KNOWN.has(event.type);
}
