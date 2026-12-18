# Code index

The host keeps an index of each repository's files, the symbols they
define and the files they import (PRD 2.0 §8.4, #509). It is brought up
to date from file sizes and times whenever it is read, and its symbols
and imports come from line patterns, not a parser
([ADR 0030](decisions/0030-index-repositories-with-line-patterns-not-a-parser.md)).

## HTTP

| Endpoint | What it does |
| :--- | :--- |
| `GET /api/projects/{id}/code-index` | Refreshes the index and returns its file, symbol and import counts. |
| `GET /api/projects/{id}/code-index/symbols?q=…&limit=…` | Where the symbols named like `q` are defined: exact names first. |
| `GET /api/projects/{id}/code-index/dependents?path=…` | The imports, in other files, that lead to `path`. |

## Agent tools (#510)

- `code_search` takes a `query` and returns where the symbols named like it
  are defined, at most 50.
- `dependents` takes a `target`, a file path or a symbol's exact name, and
  lists each file that imports that file, or the files the symbol is
  defined in.

A session's folder is indexed under the repository opened at that folder,
or, for any other folder such as a chat's, under the folder itself.
Helpers started with the subagent tool can't use either tool.

## Impact check before edits (#510)

The first time in a session the agent edits or rewrites an existing file
that more files import than the threshold, the change is held. The tool
answers with the importing files instead, the session shows them on an
impact card, and the agent is told to say what may need to change and its
plan first. Calling the tool again with the same input makes the change.

The threshold is 10 by default. Settings → Rules & Memory changes it, and
0 turns the check off. It is kept as `impact_threshold` in `rules.json`.

The check counts files that import the file itself, so a change to a
widely used function in a file few others import is not held. Edits made
by helpers are not checked.
