# Search modes

A chat has a search mode, picked in its composer (PRD 2.0 §7). The mode caps
how much of the web the agent may read for one answer: the pages it may fetch
with `web_fetch`, and the tokens those pages may add to its context. A new
chat starts in Balanced. Project sessions have no search mode and fetch
without these caps.

| Mode | Pages per answer | Tokens of pages per answer |
| :--- | ---: | ---: |
| Speed | 2 | 8,000 |
| Balanced | 5 | 30,000 |
| Quality | 12 | 100,000 |

Tokens are counted at about four characters each. A page that would go past
the token budget is cut where the budget ends, with a note saying the rest was
left out. Once an answer has used its pages or its tokens, a further fetch is
refused and the agent is told to answer from what it has read.

The caps start again with each answer. A change of mode applies from the next
answer, and the line above a finished answer names the mode it used.

The mode is saved for each chat:

- `GET /api/sessions/{id}/search-mode` reads it as `{ "mode": "balanced" }`.
- `PUT /api/sessions/{id}/search-mode` saves it. Both answer `400` for a project
  session.

The `turn_started` event carries the mode as `search_mode` for a chat.
