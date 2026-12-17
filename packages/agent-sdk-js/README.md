# ingenious-agent-sdk

Types, a parser and a client for the Ingenious
[agent event protocol](../../docs/protocol/agent-events.md), for apps
**outside** Ingenious (issue #659).

It is not part of the shipped app. The desktop and web app are Pure Rust
and read the stream with the Rust `agent-client` package; CI checks that
`apps/ui` never depends on this one (`scripts/check-agent-sdk.sh`).

It has no runtime dependencies and works wherever `fetch` streams a
response body: browsers, Node 22 and later, Deno and Bun.

> Not published yet. It is ready to publish to npm, which waits on the
> project owner's go-ahead; until then the package is marked `private`.

## Follow a run

```ts
import { connect } from "ingenious-agent-sdk";

const connection = connect({
  host: "http://127.0.0.1:3001",
  session: "SESSION_ID",
  token: process.env.INGENIOUS_TOKEN, // a paired device's token that may chat
  onEvent(event) {
    if (event.type === "text_delta") process.stdout.write(event.text);
  },
  onState(state) {
    console.error(state.state, "reason" in state ? state.reason : "");
  },
});
await connection.done;
```

`connect` replays the session's events, then streams new ones. After a
dropped connection it waits (500 ms, doubling up to 30 s) and resumes after
the last event it saw, so each event reaches `onEvent` once. It stops for
good when the host refuses (401, 403 or 404) or speaks another major
version. `close()` stops it; `last` is the sequence number to resume from.

The token goes in the `Authorization` header, never in the URL. An app the
host doesn't serve needs one even on the same machine: pair a device in
Settings and turn on Chat for it.

[`examples/follow.ts`](examples/follow.ts) is a whole program that follows
a session and approves edits; `npm test` compiles it, so it stays in step
with the SDK.

## Answer an approval

```ts
import { answerApproval } from "ingenious-agent-sdk";

const waiting = await answerApproval({
  host, session, token,
  callId: event.call_id, // from an approval_requested event
  decision: "approve",   // or "deny", "always_allow"
});
```

It resolves `true` when the agent was waiting, and `false` when nothing
waits on that call.

## Parse events yourself

`parseEvent(data)` reads one event's JSON and checks it against the
protocol's JSON Schema. A type this version doesn't know comes back as an
`UnknownEvent` (`isKnown` tells them apart), so a later minor version
doesn't break you. Bad data, and another major version, throw
`ProtocolError`. `SseParser` splits a stream's text into events.

## Develop

```sh
npm ci
npm test
```

The types in `src/events.ts` are generated from
`docs/protocol/agent-events.schema.json`: run `npm run generate` after the
schema changes. The build fails while they are out of date.
