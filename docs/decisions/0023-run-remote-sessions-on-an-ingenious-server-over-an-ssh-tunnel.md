# 0023. Run remote sessions on an Ingenious server over an SSH tunnel

- **Status:** Proposed
- **Date:** 2026-12-16
- **PRD:** §6.2 Remote execution, §6.2 Host server

## Context

PRD §6.2 Remote execution runs a project on another machine, over SSH,
with the same UI. Issue #221 asks that a project can be pointed at another
machine, that its session runs there while the UI stays the same and its
events come from the remote server, and that a machine that cannot be
reached is reported while the local session still works. The local server
already owns sessions, logs and the browser's WebSocket (PRD §6.2 Host
server); the agent, its tools and its sandbox all assume local files.

## Decision

The other machine runs its own Ingenious server, started there as usual
and bound to its own `localhost`. A project's remote names the machine as
`user@host[:port]`, the server's port there (3000 by default) and the
project's folder there; an `http://` address of an Ingenious server can be
given instead, for a tunnel or network the user already set up.

For an SSH machine the local server starts the system `ssh` client with a
local port forward (`ssh -N -o BatchMode=yes -o ExitOnForwardFailure=yes -L
127.0.0.1:<free port>:127.0.0.1:<server port> -- user@host`) and keeps the
tunnel open while it runs. `BatchMode` means the user's keys and SSH config
are used and nothing prompts. The target is checked to be a plain
`[user@]host[:port]` before it reaches `ssh`, and `--` ends the options.

A new session in such a project is created on the remote server, through
its own REST API (`POST /api/projects`, `POST /api/projects/{id}/sessions`).
The local server keeps a session record of its own and a row mapping it to
the remote session. One WebSocket per remote session relays the remote
server's events, re-addressed to the local session, into the local event
service, so they reach every tab and the local session log like any other
event; on connecting it first asks for the events after the last one it
relayed, so a reconnect misses nothing. The browser's messages, approvals,
answers and interrupts for that session, and its approval mode and model,
are forwarded to the remote server. The local agent never opens a remote
session.

After each remote turn the local server fetches the remote session's whole
log (`GET /api/sessions/{id}/log`) and keeps it beside its own session
logs as `<id>.remote.jsonl`. Resuming the session here (`POST
/api/sessions/{id}/resume-here`) refreshes that copy when the machine
answers, refuses while a turn runs there, and otherwise makes the copy the
session's own log, without its file baselines, which describe the other
machine's files. The local agent then restores the conversation from it
like after a restart, and the next message runs here. Events logged later
are numbered above every number either log used, so open tabs keep
following the session.

When the machine or its server cannot be reached as a session is created,
the session is created locally instead and its first event says why. A
lost connection, or a message that cannot be delivered, is reported in the
session; the next message reconnects. Other sessions are not affected.

## Alternatives considered

### Run the agent locally and its tools over SSH

- Pros: no Ingenious server on the other machine.
- Cons: every tool (files, search, shell, sandbox, git, terminal, preview)
  would need a remote twin, and a turn would stop when the laptop sleeps.
- Rejected because: the remote server already does all of this; relaying
  its events is far less code, and the work keeps running on that machine.

### An SSH library in the server

- Pros: no dependency on an `ssh` program.
- Cons: a new crate with its own key, agent and config handling, which
  users already have working in their `ssh` client.
- Rejected because: Principle VIII; the system client reads the user's own
  keys and `~/.ssh/config`, as git does.

### Containers

- PRD §6.2 also names containers. Not built here: issue #221 asks for
  another machine. A container running an Ingenious server can be used
  through its `http://` address.

## Consequences

- The other machine needs Ingenious installed and running, and the same
  model providers set up, since its server calls the model.
- Session routes other than messages, approvals, interrupts, approval mode
  and model (files, git, terminal, stats) still read the local copy of the
  project for a remote session.
- SSH tunnels are not available on a machine without an `ssh` client.
