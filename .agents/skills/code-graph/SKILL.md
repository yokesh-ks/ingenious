---
name: code-graph
description: Use when a question about the Ingenious codebase needs its structure rather than one text search, such as "what calls this", "how does a session request flow from the web UI to the agent", "what depends on this crate", "how do these two modules connect", "where would this change ripple", or exploring an unfamiliar area across apps/web and server before planning or refactoring. Also use when a graphify-out/ folder already exists.
license: Apache-2.0
compatibility: Requires the graphify Python package, Python 3.11+ and uv (optional).
metadata:
  context: fork
---

# Code graph

Build and query a knowledge graph of the codebase with Graphify, so
structural questions (callers, dependency paths, how two parts connect)
get a scoped answer instead of many file reads. Code is parsed locally
with tree-sitter: the code-only mode used here sends nothing off the
machine and needs no API key.

## When not to use it

- One lookup ("where is X defined"): `grep` or a file search is faster and
  needs no install. Say a graph is available if questions keep coming.
- Documentation questions: read `docs/` directly. Graphify's document mode
  sends files to a model provider; this skill does not use it.
- A full technology inventory: use `stack-recon`.

## Workflow

### 1. Check for a graph and the tool

```bash
ls graphify-out/graph.json
command -v graphify
```

If `graph.json` exists, go to step 4.

If `graphify` is missing, ask the maintainer before installing. It needs
Python 3.11.5 or later; `uv` provides one without touching the system
Python:

```bash
uv tool install graphifyy
```

The package name has two y's; the command is `graphify`. Do not run
`graphify install` or `graphify hook install`: they write agent config and
git hooks, which are project config changes the maintainer has not asked
for.

### 2. Keep the output out of Git

`graphify-out/` must never be committed. Check it is ignored:

```bash
git check-ignore -q graphify-out && echo ignored || echo NOT ignored
```

If it is not ignored, stop and ask the maintainer to add `graphify-out/`
to `.gitignore` (show the line first). Do not commit or stage it.

### 3. Build the graph, code only

From the repository root, with every model backend switched off:

```bash
GRAPHIFY_BACKEND=none GRAPHIFY_QUERY_LOG_DISABLE=1 \
  graphify extract . --code-only
```

`GRAPHIFY_BACKEND=none` guarantees no file leaves the machine even if a
model API key is set in the environment. Graphify honours `.gitignore`, so
`node_modules/`, `target/`, `dist/` and `output/` are skipped, and
`--code-only` leaves out Markdown such as `docs/reference/`. Check the
skipped-paths summary it prints. After later changes, refresh with
`graphify update .` instead of a full rebuild.

### 4. Ask scoped questions

```bash
graphify query "how does a chat message reach the agent loop"
graphify path "SessionWorkspace" "agent"
graphify explain "SandboxBadge"
```

- `query` returns a subgraph for a question (`--budget N` caps its size).
- `path A B` traces how two things connect, with the weakest hop's
  confidence.
- `explain X` describes one node and its neighbours.

A name that matches several nodes is refused with the candidates listed:
pick one and rerun. Each edge is tagged `EXTRACTED` (read from the source)
or `INFERRED` (resolved): treat `INFERRED` as a lead to confirm by reading
the file, not as fact.

### 5. Confirm and cite

Open the files the graph points to before relying on an answer, and cite
`path:line` from the source, not from the graph. The graph shows where to
look; the code is the evidence (Principle III).

## Outputs

- `graphify-out/` at the repository root (ignored, never committed).

## Red flags

- Running `graphify extract` without `--code-only` and
  `GRAPHIFY_BACKEND=none`.
- Installing the tool, or running its `install` or `hook` commands, without
  the maintainer's yes.
- `graphify-out/` showing in `git status`.
- Quoting an `INFERRED` edge as fact without reading the code.

## Provenance

Adapted from the `graphify` skill and README in
https://github.com/Graphify-Labs/graphify, path `skills/graphify/`, commit
`0d369afe6710eb9dd22366fcca1ee28024083235`, Apache License 2.0. See
`LICENSE` and `NOTICE`. Ingenious kept the query-before-rebuild rule, the
`query`, `path` and `explain` commands and the confidence tags. It reduced
the workflow to offline code-only extraction through the CLI, dropped
semantic extraction, exports, MCP and hooks, and added the install and
`.gitignore` gates.
