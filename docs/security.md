# Request and transcript safety

## Cross-site requests

The host trusts requests from this machine, so a web page open in your
browser could otherwise send it a form post or open a WebSocket. The host
refuses any write (`POST`, `PUT`, `PATCH`, `DELETE`) or WebSocket upgrade
whose `Origin` names another site, unless the request carries an
`Authorization` header, which a browser cannot add to a cross-site request
without permission the host never gives. Paired devices send their token
there, and the pairing guard checks it.

- Same origin: the `Origin` matches the `Host` the request was sent to.
- The desktop app's webview origins are allowed.
- `INGENIOUS_ALLOWED_ORIGINS` adds more, comma separated, such as a dev
  server's origin.
- Requests with no `Origin` (command-line tools) pass, unless the browser's
  `Sec-Fetch-Site` says the request is cross-site.
- Sandboxed previews under `/preview/` guard themselves.

## Secrets in transcripts

Every session event passes through a masker before it is written to the
session log or sent to a browser. It replaces with `[redacted]`:

- every value in the encrypted secret store, kept current as secrets are
  saved and removed, and provider keys from the environment;
- text shaped like a well-known key: OpenAI and Anthropic `sk-` keys,
  GitHub tokens, AWS access key ids, Slack and Google API keys, Stripe keys,
  private key blocks and `Bearer` tokens.

Values shorter than six characters are not masked, so they cannot hide
ordinary words. The model is not affected while a turn runs; what is
recorded and shown is masked. Exports redact the same secrets again
(see [backup.md](backup.md#export)).
