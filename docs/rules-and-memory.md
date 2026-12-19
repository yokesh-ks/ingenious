# Rules & Memory

Settings → Rules & Memory (PRD 2.0 §15) edits the instructions the agent
follows without opening the files, and sets how memory is kept.

## What a session reads

As each session opens, its system prompt is built from, in order:

1. **Global rules**: `AGENTS.md` in the app-data folder, for every session
   in every repository.
2. **Personal preferences**: `PREFERENCES.md` in the app-data folder.
3. **Memory nudge**: when nudges are on, a line asking the agent to suggest
   keeping a lasting preference.
4. **The repository's own `AGENTS.md`**, or a chat folder's instruction.
   Nested `AGENTS.md` files are added as the agent works under their
   folders.

Each file has a switch. Turning a repository's rules off stops sessions in
it from reading any `AGENTS.md` there; the file itself stays. The files are
read when a session opens, so a change applies from the next session.

The switches and memory controls live in `rules.json` in the app-data
folder. A missing or unreadable `rules.json` means everything is on and
memory is kept for 90 days.

## Memory

- **Memory nudges** turn the nudge line above on or off. With them on, a
  long session is also reminded to save what it learned: after every 20
  replies from the agent without a `memory_save`, the message the model
  answers next carries a short reminder. The session's log keeps no copy.
- **Retention** is how many days memory entries are kept, from 1 to 3,650.
  An entry not changed or saved again within that many days is dropped.

### Saved memories (#508)

The agent keeps short notes between sessions with two tools:

- `memory_save` keeps one note, at most 2,000 characters. Saving the same
  text again keeps it fresh rather than twice.
- `memory_read` returns the newest 30 notes, or those holding every word of
  a query.

Helpers started with the subagent tool can't use either. Settings → Rules
& Memory lists every note, newest first, with who kept it, and lets you add,
edit and delete them. Notes live in the `agent_memories` table of the
host's database.

### Impact check before edits (#510)

Settings → Rules & Memory also sets how many files may import a file before
the agent lists them and says its plan before its first change to it. See
[Code index](code-index.md).

## API

| Endpoint | What it does |
| :--- | :--- |
| `GET /api/settings/rules` | The global rules, preferences, the 50 most recent repositories' `AGENTS.md`, the memory controls and the impact threshold. |
| `PUT /api/settings/rules/global` | `{"text": "…", "enabled": true}`; writes `AGENTS.md` in the app-data folder. |
| `PUT /api/settings/rules/preferences` | The same for `PREFERENCES.md`. |
| `PUT /api/settings/rules/projects/{id}` | Writes the repository's own `AGENTS.md` and sets its switch. An empty text never creates a file the repository did not have. |
| `PUT /api/settings/memory` | `{"nudges": true, "retention_days": 90}`. |
| `PUT /api/settings/impact` | `{"threshold": 10}`; 0 to 10,000, and 0 turns the check off. |
| `GET /api/settings/memory/entries` | The saved memories, newest first. |
| `POST /api/settings/memory/entries` | `{"text": "…"}`; adds one. |
| `PUT /api/settings/memory/entries/{id}` | `{"text": "…"}`; changes one. |
| `DELETE /api/settings/memory/entries/{id}` | Deletes one. |

Each file may hold up to 256 KB. These endpoints answer only this machine.
