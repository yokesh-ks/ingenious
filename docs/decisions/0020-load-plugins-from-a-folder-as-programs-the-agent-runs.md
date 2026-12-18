# 0020. Load plugins from a folder as programs the agent runs

- **Status:** Proposed
- **Date:** 2026-12-15
- **PRD:** §6.2 Plugin architecture, §6.1 Approval modes, §6.1 Sandbox

## Context

PRD §6.2 Plugin architecture asks for new tools and model providers to be
added as plugins without touching the agent's core. A plugin tool must be
approved like a built-in one and run inside the same sandbox, and a plugin
that fails to load must leave the agent working with its built-in tools.
The server is a single Rust binary; it has no plugin runtime today.

## Decision

A plugin is a folder in `plugins/` under the data directory, holding a
`plugin.json` manifest. The manifest names the plugin and lists its tools:
each has a name, a description, a JSON Schema for its input and the command
that runs it (relative paths resolve inside the plugin's folder).

The server reads the folder at start. Each tool is offered as
`plugin__<plugin>__<tool>` through the session's `ToolBox`, beside the
built-in and MCP tools, from the next request. A call is approved like a
command and runs through the same path as the agent's shell tool, so the
sandbox, its network rule and the approval mode apply unchanged; the
input reaches the program as JSON in `INGENIOUS_TOOL_INPUT`, and its
output is the tool's result. A plugin whose manifest is missing or wrong
is listed in Settings with the reason and adds nothing.

A manifest can also list model providers: each has an id, a name, the
command that answers a request and its models. A provider is registered as
`plugin__<plugin>__<provider>`, so it never takes a built-in provider's
place, and its models join the model catalogue. The agent loop reaches it
through the same `ModelProvider` and `ModelClient` interfaces as a built-in
adapter. Each request starts the program in its folder, writes the request
(model, system prompt, messages, tools, effort, length cap) as one JSON
object to its standard input, and reads its reply as one JSON event a line
(text, reasoning, tool call, usage or error). The program runs outside the
command sandbox, like a built-in provider's own network call: it is the
model, not a command the model asked for, and it needs the network.

## Alternatives considered

### Dynamic libraries loaded into the server

- Pros: fast calls, full access to the server's types.
- Cons: a crash or a bad library takes the server down; Rust has no stable
  ABI, so a plugin must be built against the exact server version; the
  code runs outside the sandbox.
- Rejected because: a plugin tool must run inside the sandbox, and a
  failing plugin must not stop the agent.

### WebAssembly modules

- Pros: isolated, portable.
- Cons: a runtime dependency, and a tool that needs the project's files or
  programs would need a host interface rebuilt for it.
- Rejected because: Principle VIII; a program run through the sandboxed
  shell already gets the project and the same limits.

## Consequences

- A plugin can be written in any language the machine runs.
- Each call starts a process, which is slower than an in-process call.
- Plugins are installed by putting a folder in place; there is no
  marketplace or installer.
- The folder is read again when the user reloads extensions in Settings;
  a plugin that fails to reload keeps its earlier version in use.
- A provider plugin is trusted like the server itself, since it runs
  unconfined; only its tools' calls are approved and sandboxed.

## Amendment: package manifests, bounded hooks and a catalogue (#525)

Ingenious 2.0 (PRD 2.0 §4, §9) keeps the folder and the program model and
adds three things:

- A plugin may carry the package manifest every package has,
  `ingenious.package.json`. Its name, description, version and permissions
  then come from there. Its capabilities must include `tool` for tools and
  hooks and `provider` for providers, or the plugin does not load.
- `plugin.json` may list `hooks`, run before or after tool calls like the
  user's own `hooks.json` hooks. A plugin's hook runs under the session's
  sandbox narrowed to the plugin's permissions: the network only when it
  declares `network`, writing only when it declares `fs.write`, and for at
  most 30 seconds (10 when it sets no `timeout_secs`). A plugin with no
  package manifest declares nothing, so its hooks run offline and
  read-only.
- A plugin can be installed as a package from the registry that
  `INGENIOUS_REGISTRY` names: Settings → Plugins lists the registry's
  packages that add a plugin, with what each asks for. Installing checks
  the archive's integrity and its signature against the trusted keys
  (an unsigned one only when the user ticks the box). An installed plugin
  loads like any package (#430): once switched on with every permission
  granted, and only while its files still match the kept archive. One
  that fails that check stops at once; no earlier version stays in use.
  Switching it, answering its permissions and uninstalling it reload the
  plugins.

The last consequence above changes: plugins can now be installed from a
catalogue as well as by putting a folder in place. A package plugin's id
is its package id with every character a tool name cannot hold made `-`.
A plugin package names `plugin.json` among its entry points, for example
`"entrypoints": { "plugin": "plugin.json" }`.
