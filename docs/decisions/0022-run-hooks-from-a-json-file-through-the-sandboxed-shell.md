# 0022. Run hooks from a JSON file through the sandboxed shell

- **Status:** Proposed
- **Date:** 2026-12-15
- **PRD:** §6.1 Hooks, §6.1 Sandbox

## Context

PRD §6.1 Hooks lets the user run their own scripts before or after the
agent's tool calls, for example to format a file after every edit or to
block certain commands. Epic #183 settles that hooks are the user's own
files, so Ingenious ships none. A hook that blocks a call must stop it and
tell the agent why, a hook that fails must not lose the turn, and hook
scripts must run under the same sandbox rules as the agent's commands.

## Decision

Hooks are listed in `hooks/hooks.json` under the app-data folder. Each
entry names when it runs (`before` or `after`), the tools it runs for (all
tools when the list is empty), a shell command, and an optional timeout
(60 seconds by default). A command that starts with `./` or `../` runs a
script kept beside the file. The file is read at every tool call, so an
edit applies from the next call and needs no reload.

A hook runs through the same path as the agent's shell tool: the session's
sandbox and policy, in the project folder. The call is passed in the
environment: `INGENIOUS_HOOK`, `INGENIOUS_TOOL_NAME`, `INGENIOUS_TOOL_INPUT`
(the arguments as JSON), `INGENIOUS_FILE` (the absolute path a `write` or
`edit` changes), `INGENIOUS_TOOL_FAILED` after the call, and
`INGENIOUS_HOOKS_DIR`.

Hooks before a call run before it is offered for approval. One that exits
with code 2 stops the call: the tool does not run, and its result is an
error that names the hook and carries what the hook printed, which the
agent reads. Any other failure (another exit code, a timeout, a sandbox
that refuses it, an unreadable `hooks.json`) is added as a note to the
tool's result, and the call goes on. After an edit, the file is read again
once its hooks have run, so the session's diff shows the file as the hooks
left it, and the result tells the agent to read it again if they changed
it. Helper agents' calls run the same hooks. `subagent` and `skill_save`
calls are not hooked themselves; the helper's calls and the saved skill's
approval are.

## Alternatives considered

### Hooks managed in Settings and stored in the database

- Pros: edited in the web UI like MCP servers.
- Cons: a new page, API and table for what is a short list of commands the
  user writes anyway; scripts still live on disk.
- Rejected because: Principle VIII; the epic settled that hooks are the
  user's files, and a file can be kept beside the scripts it runs.

### Run hooks outside the sandbox

- Pros: a formatter installed anywhere can write anywhere.
- Cons: a hook could do what the agent's own commands may not.
- Rejected because: hook scripts must follow the same sandbox rules as
  shell commands.

## Consequences

- Any program that runs in the sandbox can be a hook.
- Each matching hook starts a process, which slows the calls it matches.
- A blocking hook can be bypassed only by editing the user's own file.
- There is no UI for hooks yet; the user edits `hooks.json`.
