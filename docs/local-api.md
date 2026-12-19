# Local API

Other apps and scripts use Ingenious through its local API with a key made
in **Settings → Local API**. Each key has scopes (`chat`, `models`, `mcp`)
and a rate limit; a new key is shown once.

- OpenAI-compatible endpoints at the host's `/v1`: `GET /v1/models` and
  `POST /v1/chat/completions` (issue #479).
- The MCP server at `/mcp` (issue #481, see [mcp-server.md](mcp-server.md)).

Send the key as `Authorization: Bearer ing_…`.

## OpenAPI document

The host describes the keyed endpoints in an OpenAPI 3.1 document at
`/api/openapi.json` (issue #480). Each operation names the scope it needs
in `x-ingenious-scope`. The routes the app itself uses are not part of it,
because they are not a public contract and may change between versions.

## Playground

The bottom of Settings → Local API has a playground:

1. Pick an endpoint. The list comes from the OpenAPI document.
2. Paste a key. A key made a moment ago on the same page fills in by
   itself.
3. Edit the request body if the endpoint takes one; it starts from the
   document's example.
4. Press **Send request**. The status and the body show as the host gave
   them, errors included, so a missing scope or a rate limit reads the same
   way a client would see it.

A request with `"stream": true` shows the raw server-sent events.
