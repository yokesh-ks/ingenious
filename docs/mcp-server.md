# Ingenious as an MCP server

Other agents, such as Claude Code, Cursor or another Ingenious, can use
Ingenious through the [Model Context Protocol](https://modelcontextprotocol.io)
(Issue #481, PRD 2.0 §7).

## Tools

| Tool | What it does |
| --- | --- |
| `ask` | Sends `prompt` to a model and returns its answer. Uses your default model unless `model` names one as `provider/model`. `system` is optional. |
| `search` | Searches the messages of your earlier sessions for `query` and returns each matching session with excerpts. `limit` is 1 to 20 (default 5). |
| `list_work_items` | Lists work items, most recently changed first. Filter with `state` (`backlog`, `todo`, `in_progress`, `done`, `cancelled`) or `text`; `limit` is 1 to 200 (default 50). |
| `create_work_item` | Adds a work item with `title`, and optionally `description` and `state`. Your rules for new items run on it, as when you add one on the Work page. |

## Transports

### stdio

An agent that starts Ingenious itself runs:

```sh
ingenious mcp --stdio
```

Messages are newline-delimited JSON-RPC on stdin and stdout; logs go to
stderr. It opens the same database as the host (`--db-path`), so it needs
no key. For example, in an MCP client's configuration:

```json
{"mcpServers": {"ingenious": {"command": "ingenious", "args": ["mcp", "--stdio"]}}}
```

### HTTP and SSE

The running host also serves MCP:

- Streamable HTTP: `POST http://127.0.0.1:<port>/mcp`. Each request
  carries one JSON-RPC message or a batch; the answer comes back as JSON,
  and a notification gets `202 Accepted`.
- SSE (the older transport): `GET /mcp/sse` opens a stream whose first
  `endpoint` event names where to post, `/mcp/messages?session_id=…`.
  Each answer then arrives on the stream as a `message` event.

Both need a key from **Settings → Local API** with the **MCP** scope, sent
as `Authorization: Bearer ing_…`. The key's rate limit counts every
request. Requests a browser sends from another site are refused, as for
the rest of the host.

## Limits

- `ask` is one question and one answer: no tools, no history.
- Answers come back whole; there are no progress notifications.
- The server offers tools only, not resources or prompts.
