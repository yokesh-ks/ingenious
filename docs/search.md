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

## API

| Route | What it does |
|---|---|
| `GET /api/settings/search` | `SearchEngines`: the address, the engines, and any problem reaching them |
| `PUT /api/settings/search` | `SaveSearchInstance`: sets or removes the address |
| `PUT /api/settings/search/engines/{name}` | `SetSearchEngine`: turns one engine on or off |

Errors: `search_url_invalid` (400), `search_not_set` (409),
`search_instance_unreachable` (502).
