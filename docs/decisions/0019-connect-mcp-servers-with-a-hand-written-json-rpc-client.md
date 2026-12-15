# 0019. Connect MCP servers with a hand-written JSON-RPC client

- **Status:** Proposed
- **Date:** 2026-12-15
- **PRD:** §6.1 MCP tools, §6.1 Approval modes, §8 Architecture

## Context

PRD §6.1 MCP tools lets users connect Model Context Protocol servers,
local or remote, to give the agent extra tools. A local server is a
program that speaks JSON-RPC 2.0 over its standard input and output; a
remote one speaks it over Streamable HTTP. The agent needs only the
handshake, the tool list and tool calls. Epic #174 settles that MCP
servers run outside the command sandbox, since a server needs network
access the sandbox denies by default.

## Decision

Write a small MCP client in the `agent` crate (`extensions::mcp`): one
JSON message a line over a child process's pipes, and POST requests with
`reqwest` for a remote server, reading a reply sent as JSON or as an event
stream with the existing `sse` parser. It sends `initialize`,
`notifications/initialized`, `tools/list` (following pages) and
`tools/call`, answers a server's `ping`, and sends
`notifications/cancelled` when the user stops a turn.

Each server's tools are offered as `mcp__<server>__<tool>` beside the
built-in tools, from the request after the server connects. They go
through the session's `ToolBox`: a read-only turn and a quick answer do not
offer them, and each call is approved like a command (it acts outside
Ingenious's view), unless the session runs in Full auto.

Servers are configured in Settings. The non-secret part is saved as JSON in
the `settings` table; sign-in values (environment variables for a local
server, request headers such as `Authorization` for a remote one) are
stored encrypted like provider keys (ADR 0008). A server that fails to
start is reported with the end of its error output and adds no tools; one
that fails on a restart keeps its earlier connection in use.

## Alternatives considered

### The official Rust MCP SDK (`rmcp`)

- Pros: complete protocol coverage, maintained with the specification.
- Cons: a macro-heavy dependency tree for four calls, and its transports
  bring their own HTTP and process choices beside the ones already here.
- Rejected because: Principle VIII favours the smaller part; the subset
  used here is a few hundred lines.

### Run MCP servers inside the command sandbox

- Pros: a server could not write outside the project.
- Cons: most servers need the network or the user's own credentials and
  files, which the sandbox denies.
- Rejected because: epic #174 settles that servers run outside it; the
  approval on each call is the user's check instead.

## Consequences

- Sign-in is a token or header the user pastes; an OAuth browser sign-in
  for remote servers is not built.
- Resources, prompts, sampling and other server features are not used.
- A tool's name and description live for the life of the process, since
  tool definitions hold static text.
