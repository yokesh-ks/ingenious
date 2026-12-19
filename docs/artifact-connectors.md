# Live data in artifacts

An artifact page can call the tools of your connected connectors (MCP
servers and programs on the RPC tool bridge) for live data, such as a
dashboard that reads the latest numbers each time you open it. It can
only call the tools you allowed for that artifact.

## In a page

```js
const text = await window.ingenious.callTool("mcp__sales__totals", { month: "2026-12" });
```

`callTool` returns a promise of the tool's text output. It fails with an
error when the tool fails, when you don't allow the tool, or when the page
is opened outside Ingenious.

## How it works

- `/a/{id}` is a page of the host's own. It shows the artifact in a
  sandboxed frame from `/a/{id}/page`, which keeps the same strict policy
  as before: no network access of its own.
- `/a/{id}/page` adds a small script that defines `window.ingenious`. A
  call goes to the host page by `postMessage`, and the host page calls the
  API. The host page accepts calls only from its own frame.
- When the artifact may not call the tool yet, the host page asks you
  above the frame, out of the artifact's reach: **Allow** lets this
  artifact call that tool from now on; **Don't allow** refuses the call.
- Every call is recorded, refused calls too.

## API

| Method and path | What it does |
| --- | --- |
| `GET /api/artifacts/{id}/tools` | The tools the artifact may call, and its last 50 calls |
| `PUT /api/artifacts/{id}/tools/{tool}` | Lets the artifact call `tool` |
| `DELETE /api/artifacts/{id}/tools/{tool}` | Takes that back |
| `POST /api/artifacts/{id}/tools/call` | `{tool, input}`: runs an allowed tool, answering `{output, is_error}` |

A call to a tool the artifact may not call answers 403 with code
`artifact_tool_not_approved`; a name that is not a connected connector
tool answers 400 with `artifact_tool_unknown`. Input is at most 64 KB.

## Limits

- Only connector tools: not the agent's built-in tools or plugin tools, and
  not a tool that asks before every call, such as one that acts in your
  browser.
- Older versions (`/a/{id}/v/{n}`) and shared links serve the page
  without the bridge.
- The question above the frame is in English for now.
