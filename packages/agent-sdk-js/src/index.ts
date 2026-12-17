// The Ingenious agent event SDK (issue #659): types, a parser and a client
// for the agent event protocol, for apps outside Ingenious. The Ingenious
// app itself does not use it.

export * from "./events.js";
export { isKnown, MAJOR_VERSION, parseEvent, ProtocolError, type UnknownEvent } from "./parse.js";
export { type SseFrame, SseParser } from "./sse.js";
export {
  answerApproval,
  approvalUrl,
  type ApprovalOptions,
  connect,
  type Connection,
  type ConnectionState,
  type ConnectOptions,
  eventsUrl,
  type HostOptions,
} from "./client.js";
