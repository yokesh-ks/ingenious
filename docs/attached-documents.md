# Attached documents

A chat can take documents to answer questions about (issue #472). Attach a
PDF or a text file with **Attach document** above the chat's composer; each
document shows as a chip with its page count, and the chip's × takes it off.

## How a question is answered

1. The host reads the file once, when it is attached:
   - a PDF page by page, with the same engine that draws PDF previews; a
     scanned page with no text layer gives no text;
   - a text file (`.txt`, `.md`, `.csv`, `.json`, `.html` and the like)
     whole, without pages.
2. The text is split into passages of about 1,200 characters. A passage
   never spans two pages, so each keeps its page number.
3. With each message, the model is told which documents are attached. It
   calls the `document_search` tool with the question; the tool ranks the
   passages by BM25 and returns the best ones, each labelled
   `[name, p. N]`, until about 4,000 tokens (the model may ask for 500 to
   12,000). Passages that did not fit are counted, so the model can search
   again with narrower words.
4. The answer cites the pages it used, as `(name, p. N)`.

A large document never has to fit in the conversation whole: only the
passages that match go to the model, within the token budget.

## Limits

| What | Limit |
| --- | --- |
| File size | 50 MB |
| Pages read | 2,000 |
| Passages per document | 20,000 |
| Tool result | 500 to 12,000 tokens, 4,000 unless the model asks |

Attaching a file with the same name replaces the earlier copy. Documents
belong to one chat and are deleted with it. Project sessions don't take
documents; their files are in the project.

## API

| Method | Path | Body | Returns |
| --- | --- | --- | --- |
| `GET` | `/api/sessions/{id}/documents` | | `ChatDocument[]` |
| `PUT` | `/api/sessions/{id}/documents/{name}` | the file's bytes | `ChatDocument` |
| `DELETE` | `/api/sessions/{id}/documents/{name}` | | `204` |

A file that is neither a PDF nor text is refused with `415`
(`document_type`), a PDF that can't be read or a file with no text with
`422` (`pdf_unreadable`, `no_text`), and a project session with `400`.
