# Scratchpads

A scratchpad is a page of notes (PRD 2.0 §7, issue #474). Open **Chat →
Scratchpads** in the sidebar to see them all and start one.

## Starting one

Start a scratchpad blank or from a template: meeting notes, research notes,
a decision record or a daily plan. A template's headings come in the
language Ingenious is set to; after that the text is yours to change.

## Saving and versions

The scratchpad saves a moment after you stop typing. Each save is kept as a
version, except that saves less than a minute apart share one, so a burst
of typing makes one version rather than many. The newest 200 versions are
kept.

**Versions** lists them, newest first, with what made each: created,
edited, added by the chat, or restored. **Restore** puts an older version
back as a new version, so the text it replaces can be restored in turn.

## The chat beside it

**Chat** opens a chat beside the scratchpad. The first time, Ingenious
starts a chat with your default model, named after the scratchpad; after
that the same chat opens. It also appears among your chats.

That chat has two tools no other chat has:

| Tool | What it does |
| --- | --- |
| `scratchpad_read` | Reads the scratchpad as it is now (up to 20,000 characters). |
| `scratchpad_insert` | Adds text to the end of the scratchpad, after a blank line, as a version of its own. |

Ask it, for example, to "add a summary of the action items to my notes".
The editor shows the new text within a few seconds. If you were typing when
the chat added text, your text is saved and the chat's addition follows it;
if the chat's change can't be placed after your text, your text is saved and
the chat's version stays in **Versions**.

Deleting a scratchpad deletes its versions. Its chat stays in your chats.

## Presentations (Beta)

**Make presentation** downloads the scratchpad as a PowerPoint deck
(`.pptx`). The scratchpad's title goes on the title slide, and each heading
starts a slide: its list items become bullets (an indented item becomes a
sub-bullet) and its paragraphs become the speaker notes. Text before the
first heading makes a slide under the scratchpad's title. A slide holds at
most 6 bullets, so a longer list continues on a slide marked "(2/2)", and at
most 4 sub-bullets under a bullet, the rest going to the notes. Code blocks
and tables are left out.

The deck is written by the slide-deck skill's script (ADR 0022), so it needs
Node.js 18 or later and the built-in skills, as `npx ingenious` provides.
Without them the download is refused with 503 `presentation_unavailable`; a
scratchpad with nothing to put on slides is refused with 400
`presentation_empty`.

## Promoting to the Wiki or an artifact

**Promote to Wiki** makes the scratchpad a Work Wiki page with the same
title and text. **Publish as Artifact** publishes it as a document artifact,
with its headings, lists, code blocks and paragraphs laid out as a page.
Both need a title and some text, and wait until the latest edits are saved.
The scratchpad then links to the page and the artifact. Promoting it again
updates the same Wiki page and publishes a new version of the same
artifact; if the page or artifact was deleted, a new one is made. A
scratchpad with no title is refused with 400 `scratchpad_untitled`, and one
with no text with 400 `scratchpad_empty`.

## API

| Method and path | What it does |
| --- | --- |
| `GET /api/scratchpads` | Every scratchpad, most recently changed first. |
| `POST /api/scratchpads` | Starts one: `title`, `body` and `template`, all optional. |
| `GET /api/scratchpads/{id}` | One scratchpad. |
| `PUT /api/scratchpads/{id}` | Saves `title` and `body`. With `base` (the `updated_at` the editor read), a scratchpad changed since is refused with 409 `scratchpad_changed`. |
| `DELETE /api/scratchpads/{id}` | Deletes it and its versions. |
| `GET /api/scratchpads/{id}/versions` | Its kept versions, newest first. |
| `POST /api/scratchpads/{id}/versions/{seq}/restore` | Restores version `seq` as a new version. |
| `POST /api/scratchpads/{id}/chat` | Opens the chat beside it, starting one the first time. |
| `GET /api/scratchpads/{id}/presentation` | The scratchpad as a `.pptx` download (Beta). |
| `POST /api/scratchpads/{id}/promote/wiki` | Makes it a Work Wiki page, or updates the page it became. |
| `POST /api/scratchpads/{id}/promote/artifact` | Publishes it as a document artifact, or a new version of the one it became. |

A scratchpad holds at most 1 MiB of text; a longer save is refused with 413
`scratchpad_too_long`.
