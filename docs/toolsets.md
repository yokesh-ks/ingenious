# Toolsets and the tool bridge

PRD 2.0 §9, issue #526.

Every tool the agent can offer belongs to one **toolset**. A session, or a
bot, turns toolsets on and off; the agent is offered only the tools of the
toolsets that are on, and a call to any other tool is refused.

## Toolsets

| Id | Tools |
| --- | --- |
| `core` | Planning, questions to the user and subagents. Always on. |
| `files` | `read`, `write`, `edit`, `glob`, `grep` |
| `shell` | `bash` |
| `web` | `web_fetch` |
| `browser` | The browser tools |
| `preview` | `preview_open`, `publish_artifact` |
| `chat` | `present_files`, `document_search`, the scratchpad |
| `memory` | `memory_save`, `memory_read`, `session_search` |
| `skills` | `skill_load`, `skill_save` |
| `mcp:<server>` | The tools of one MCP server |
| `plugin:<id>` | The tools of one plugin |
| `rpc:<bridge>` | The tools a program registered over the tool bridge |

A session starts with every toolset on. The wrench button in a session's
header lists the toolsets with their tools and turns them on and off; the
choice applies from the next request and is kept with the session. In a
bot's chat the choice is the bot's, and it follows the bot into its chat
whenever that opens.

Host routes:

- `GET /api/toolsets`: every toolset the agent can offer now, with its tools.
- `GET`/`PUT /api/sessions/{id}/toolsets` and `GET`/`PUT /api/bots/{id}/toolsets`:
  `{ "toolsets": ["files", "mcp:github"] }`, or `{ "toolsets": null }` for
  every toolset. `core` is left out because it is always on.

Changing toolsets is for this machine only; a paired device may read them.

## The RPC tool bridge

A program on this machine can add tools of its own by opening a WebSocket
to `/api/tool-bridge` and speaking JSON-RPC 2.0. Its tools last as long as
the connection, and only this machine may connect.

Register the tools, naming the bridge with 1 to 32 lowercase letters,
digits, `-` or `_` (at most 100 tools):

```json
{"jsonrpc": "2.0", "id": 1, "method": "register", "params": {
  "name": "notes",
  "tools": [{
    "name": "add_note",
    "description": "Add a note",
    "input_schema": {"type": "object", "properties": {"text": {"type": "string"}}}
  }]
}}
```

The host answers with the toolset and the names the agent sees:

```json
{"jsonrpc": "2.0", "id": 1, "result": {"toolset": "rpc:notes", "tools": ["rpc__notes__add_note"]}}
```

Registering again replaces the bridge's tools. When the agent uses one, the
host sends a call, which the program answers with the same id:

```json
{"jsonrpc": "2.0", "id": 7, "method": "call", "params": {"tool": "add_note", "arguments": {"text": "milk"}}}
{"jsonrpc": "2.0", "id": 7, "result": {"output": "saved", "is_error": false}}
```

A plain string result is taken as the output; a JSON-RPC error fails the
tool call. A call waits at most five minutes, and stopping the turn
abandons it. Bridge tools act outside the agent's view, so each call is
asked about like a shell command, as MCP tools are, unless the session runs
in full auto.
