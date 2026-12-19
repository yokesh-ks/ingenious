# Agent event protocol

Version **1.0**. Issue #602, PRD 2.0 §20.

The host streams a session's agent run as typed Server-Sent Events. The
agent-ui packages, their bridges and apps outside Ingenious read this
stream instead of the host's internal session log, so the host can change
its log without breaking them.

- Rust types: `api_types::AgentEvent` and `api_types::AgentEventEnvelope`
  (`server/crates/api-types/src/agent_events.rs`).
- JSON Schema: [`agent-events.schema.json`](agent-events.schema.json).
  A test checks that every Rust event matches it.
- Clients: `packages/agent-client` (Rust, used by the app) and
  `packages/agent-sdk-js` (TypeScript, for apps outside Ingenious), whose
  types are generated from the schema.

## Endpoint

```
GET /api/sessions/{id}/agent-events
Accept: text/event-stream
```

- `200` with `Content-Type: text/event-stream`. The stream stays open.
- `404` with code `session_not_found` when the session doesn't exist.
- Another device needs a pairing token with the Chat capability, as for
  the rest of `/api/sessions` ([pairing.md](../pairing.md)). A browser
  `EventSource` can't set headers, so it passes the token as
  `?access_token=`.

The stream first replays the session's logged events, then sends new ones
as they happen. Every 15 seconds without an event it sends a comment line
(`: keep-alive`), which clients ignore.

## Answering an approval

```
POST /api/sessions/{id}/agent-events/approvals/{call_id}
Content-Type: application/json

{"decision": "approve"}
```

`decision` is one of the `ApprovalDecision` values (`approve`, `deny`,
`always_allow`). The host answers the approval the agent waits on for that
tool call, the same way the app's socket does (issue #658).

- `204` when the agent was waiting on it. The answer shows on the stream
  as `approval_resolved`.
- `404` with code `approval_not_found` when nothing waits on that call.
- Another device needs a token with the Chat capability, as for the stream.

## Sending a message

```
POST /api/sessions/{id}/agent-events/messages
Content-Type: application/json

{"text": "Summarise this page"}
```

Sends the user's message to the session, the same way the app's socket
does: it starts a run, or steers the running one (issue #581). `tools` is
optional; `false` sends a quick answer, with no tools offered. `images` is
optional too: a list of `{"name", "media_type", "data"}` objects, with the
image's bytes base64-encoded, that reach the model as image parts, such as
a screenshot the Chrome extension captured (#582). The body may be up to
8 MiB.

- `202` once the session has it. The run shows on the stream, starting
  with `run_started`, or `error` when it can't start.
- `400` with code `empty_message` when `text` is blank and there are no
  images.
- `404` with code `session_not_found` when the session doesn't exist.
- Another device needs a token with the Chat capability, as for the stream.

## Pages on another origin

The bridges in `packages/agent-bridge` run on web pages that are not the
host's own, and the Chrome extension runs on its own origin. The routes
above answer such a page (issues #658, #581):

- A preflight (`OPTIONS`) gets `Access-Control-Allow-Origin` for the page's
  origin, methods `GET, POST` and headers `authorization, content-type,
  last-event-id`. It needs no token and shows nothing.
- The request itself needs a paired device's token with the Chat
  capability, in `Authorization: Bearer` or `?access_token=`, **even from
  this machine**, where the host otherwise asks for no token. Without one
  it is refused with `401` and code `token_required`, and has no
  `Access-Control-Allow-Origin`, so the page can't read anything. This is
  what keeps any site open in the user's browser from reading their
  sessions or answering an approval on this machine.
- With a token, the response carries `Access-Control-Allow-Origin` for
  that origin and `Vary: Origin`.

Requests with no `Origin`, and those from the host's own pages, the
desktop app or an origin in `INGENIOUS_ALLOWED_ORIGINS`, are unchanged.
Every other `/api` route still refuses pages on another origin.

## Resuming

Every event carries its sequence number as the SSE `id`. To resume after a
dropped connection, send it back:

- the `Last-Event-ID` header, which `EventSource` sends by itself, or
- `?after=<seq>`, which wins over the header.

The stream then sends only events with a higher sequence number. Without
either, it replays the whole session from the start. Sequence numbers rise
within a session and are never reused.

## Wire form

```
id: 42
event: text_delta
data: {"v":"1.0","session_id":"s1","seq":42,"ts":1765990000000,"type":"text_delta","text":"Hello"}

```

`event` repeats `type`, so a client can use `addEventListener` per type or
read `type` from the JSON. Every event has the envelope fields:

| Field | Meaning |
|---|---|
| `v` | Protocol version, `"1.0"` |
| `session_id` | The session the event belongs to |
| `seq` | Sequence number, the same as the SSE `id` |
| `ts` | Milliseconds since the Unix epoch (0 in very old logs) |
| `type` | The event type below |

## Events

| `type` | Fields | Meaning |
|---|---|---|
| `run_started` | `turn`, `message` | A run (turn) began. `message` is the user's message that started it, or `null`. |
| `text_delta` | `text` | A piece of the assistant's reply as it streams. |
| `reasoning_delta` | `turn`, `step`, `text` | A piece of the model's visible reasoning. |
| `message_completed` | `turn`, `step`, `text` | The assistant's whole reply for one step. |
| `tool_call` | `call_id`, `name`, `args` | The agent called a tool. `args` is the tool's JSON input. |
| `tool_result` | `call_id`, `output`, `is_error` | A tool returned. |
| `approval_requested` | `call_id`, `kind`, `command`, `path`, `diff` | The run waits for the user. `kind` is `edit`, `command`, `skill`, `browser_tab` or `web_fetch`. |
| `approval_resolved` | `call_id`, `decision` | The user answered: `approve`, `deny` or `always_allow`. |
| `run_finished` | `turn`, `reason` | The run ended. `reason.kind` is `completed`, `interrupted` or `error` (with `code` and `message`). |
| `error` | `message` | Something failed outside a run. |

A typical run is `run_started`, any number of `reasoning_delta`,
`text_delta`, `tool_call` and `tool_result` (with an `approval_requested`
and `approval_resolved` pair where the user must approve), one
`message_completed` per step, then `run_finished`.

Answering an approval is not part of this stream; clients use the host's
approval API.

## Versioning

`v` is `major.minor`.

- A **minor** change adds an event type or an optional field. Clients must
  ignore event types and fields they don't know.
- A **major** change removes or reshapes an event or field, and raises
  the major version. Clients should check the major version of `v`.
