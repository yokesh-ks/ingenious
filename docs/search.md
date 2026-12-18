# Private web search

Chat answers can search the web through **your own SearXNG instance** (PRD
2.0 §7). Searches go only to the address you set; nothing else is asked.

## Set it up (issue #468)

1. Run SearXNG somewhere you trust, such as `http://localhost:8888`.
2. In its `settings.yml`, add `json` to `search.formats`, so it can answer
   Ingenious in JSON.
3. Open **Settings → Search**, enter the address and save.

The page then lists the instance's engines. Turning one off, or on, changes
the next search. Only the choices that differ from the instance's own
defaults are kept, and they are sent with each search as `enabled_engines`
and `disabled_engines`. Changing the address forgets the choices made for
the old instance. An empty address turns web search off.

When the instance doesn't answer, the page says why and keeps the address.

## The `web_search` tool

The agent searches with `web_search`. It takes a `query`, and optionally
SearXNG `categories`, `domains` to keep results to, and a `page`. It returns
up to 10 results (title, address, snippet) and related searches. Results are
untrusted web content: the agent reads the pages it relies on with
`web_fetch` and cites them. Like `web_fetch`, it needs network access in the
session's sandbox. Without an instance, it tells the agent to answer without
the web and say so.

## A chat's sources and sites (issue #466)

In a chat's composer, the search panel next to the search mode picks where
its searches look:

| Source | SearXNG category |
|---|---|
| Web | `general` |
| Discussions | `social media` |
| Academic papers | `science` |

No source ticked leaves the choice to the instance. The panel also takes up
to 20 sites, one per line. They are saved as bare site names such as
`arxiv.org` (scheme, `www.`, path and port are dropped), and only results on
those sites and their subdomains are kept.

When `web_search` names no categories, it uses the chat's sources. When the
chat lists sites, a search keeps only the sites it names that the chat
allows, or all of the chat's sites when it names none of them. Both are
saved with the search mode in `GET`/`PUT /api/sessions/{id}/search-mode`
(`SearchSettings.sources` and `SearchSettings.domains`). A site that isn't a
site name answers `search_domain_invalid` (400); more than 20 answers
`search_domains_too_many` (400).

## Pictures and videos (issue #467)

Above a chat's composer, **Pictures and videos** opens a small gallery. The
user types a search, picks Images or Videos, and presses Search. Nothing is
searched before that. The search goes to the user's instance in its `images`
or `videos` category, keeps to the chat's sites, and returns up to 24 results
that have a picture. Each tile opens the page it came from in a new tab.
Pictures load only when their tile is on screen (`loading="lazy"`), and send
no referrer.

`GET /api/sessions/{id}/media?q=…&kind=images|videos&page=1` answers
`MediaResults`. Errors: `media_query_empty` (400), `search_not_set` (409),
`search_instance_unreachable` (502).

## History and follow-ups (issue #471)

Every `web_search` the agent runs and every gallery search the user runs is
kept in this machine's database (`search_history`), with its chat, words,
kind (`web`, `images`, `videos`) and time. Settings → Search lists the
newest 200; each can be removed, or the whole history cleared. Nothing
sends it anywhere.

| Route | What it does |
|---|---|
| `GET /api/search-history` | `SearchHistoryEntry[]`, newest first |
| `DELETE /api/search-history` | clears it |
| `DELETE /api/search-history/{id}` | removes one; `search_history_not_found` (404) |

After each completed answer in a chat, the server asks the chat's model
for up to three follow-up questions about the last question and answer
(one request, no tools, at most 300 tokens). They arrive as a `follow_ups`
session event, with the tokens they used, which count in the session's
usage and budget. The transcript shows them under the answer until the
next turn starts; a click sends one.

## API

| Route | What it does |
|---|---|
| `GET /api/settings/search` | `SearchEngines`: the address, the engines, and any problem reaching them |
| `PUT /api/settings/search` | `SaveSearchInstance`: sets or removes the address |
| `PUT /api/settings/search/engines/{name}` | `SetSearchEngine`: turns one engine on or off |

Errors: `search_url_invalid` (400), `search_not_set` (409),
`search_instance_unreachable` (502).
