# Usage providers

The Usage page shows what AI providers report about an account: meters with
the share of a limit that is used, balances, and request and token counts
(PRD 2.0 §14). Only numbers the provider reports are shown; nothing is
estimated.

The host asks each provider that has a key every five minutes. After a
failure it waits a minute, then twice as long after each further failure, up
to an hour. Readings are kept for 400 days.

## Built in

| Provider | Asks | Shows | Key |
| :--- | :--- | :--- | :--- |
| OpenRouter | `GET /api/v1/key` | Spend today, this week, this month and in total; what is left of the key's limit; the limit as a meter | The **OpenRouter** model provider's |
| DeepSeek | `GET /user/balance` | Balance, granted and topped-up amounts, per currency | The **DeepSeek** model provider's |

## Packages

Other providers come as packages, so they can be added without a new host.
This repository ships these in `packages/usage-providers/`:

| Package | Provider | Asks | Shows | Key |
| :--- | :--- | :--- | :--- | :--- |
| `dev.ingenious.usage-provider-vercel-ai-gateway` | Vercel AI Gateway | `GET https://ai-gateway.vercel.sh/v1/credits` | Credit balance, credit used to date, and the Token Pass meter with its reset time when the team has one | The **Vercel** model provider's |
| `dev.ingenious.usage-provider-moonshot` | Moonshot AI (Kimi) | `GET https://api.moonshot.ai/v1/users/me/balance` | Available balance, cash and vouchers | A custom model provider with the id `moonshot` and the base URL `https://api.moonshot.ai/v1` |

Install one with `ingenious install <id>`, then allow its `network`
permission in Settings → Extensions. It shows on the Usage page from the
next reading; switching it off removes it at once.

### Writing one

A usage-provider package is a normal [package](../packages/manifest.md)
that declares the `provider` capability, asks for the `network`
permission, and names a usage file under the `usage` entrypoint:

```json
"capabilities": ["provider"],
"permissions": ["network"],
"entrypoints": { "usage": "usage.json" }
```

The usage file says where to ask and which numbers of the JSON answer to
keep. Every number is found by a [JSON pointer](https://www.rfc-editor.org/rfc/rfc6901)
and may be a JSON number or a string that holds one.

```json
{
  "provider": "vercel",
  "name": "Vercel AI Gateway",
  "kind": "credits",
  "key_provider": "vercel",
  "base_url": "https://ai-gateway.vercel.sh/v1",
  "path": "/credits",
  "meters": [
    { "label": "token_pass", "limit": "/token_pass/granted",
      "remaining": "/token_pass/remaining", "resets_at": "/token_pass/resets_at",
      "optional": true }
  ],
  "balances": [
    { "label": "balance", "amount": "/balance", "currency": "USD" }
  ]
}
```

| Field | Rule |
| :--- | :--- |
| `provider` | The provider's id: lowercase letters, digits, `-` and `_`. A built-in provider's id, or one another package already uses, leaves the package out. |
| `name` | Shown on the Usage page. |
| `kind` | `api_key`, `credits` or `subscription`. |
| `key_provider` | The model provider whose saved key is sent, as `Authorization: Bearer <key>`. |
| `base_url` | An `https` address on the same host the model provider uses (see below). |
| `path` | Added to `base_url` and asked with `GET`. Starts with `/`. |
| `meters[]` | `label`, and either `percent`, or `limit` with one of `used` and `remaining`. Optional `resets_at`: an RFC 3339 time or seconds since 1970. A meter whose limit is 0 is left out. |
| `balances[]` | `label`, `amount` and `currency`, an ISO 4217 code. |
| `requests`, `tokens` | Optional pointers to counts. |
| `optional` | On a meter or balance: leave it out when its numbers are missing or null, rather than failing the reading. |

Labels are ids that the Usage page names in the reader's language. It knows
`key_limit` and `token_pass` for meters, and `balance`, `spent`,
`spent_today`, `spent_this_week`, `spent_this_month`, `remaining`, `granted`,
`topped_up`, `cash` and `voucher` for balances. Any other label shows as
written.

A file with a problem is left out, and the host log says why.

### Where the key may go

A packaged provider sends the user's key for `key_provider`, so the host only
sends it to the host that model provider already talks to: the base URL the
user set for it, or the one it ships with. A package whose `base_url` names
another host gets no reading, and the Usage page shows "the request was not
sent" for it.

## Not supported

These services have no API that reports an account's usage to the key the
app holds, so there is no provider for them:

| Service | Why |
| :--- | :--- |
| Claude Pro and Max plans | The plan's limits are not offered through any public API. |
| Anthropic API | Usage and cost reports need an organisation admin key, not the API key that runs models. |
| ChatGPT Plus, Pro and Codex plans | The plan's limits are not offered through any public API. |
| OpenAI API | Usage and cost reports need an organisation admin key, not the API key that runs models. |
| OpenRouter credits | `GET /api/v1/credits` needs a management key; the built-in provider reads the API key's own spend and limit instead. |
| Google Gemini API | No usage or billing endpoint for API keys; usage is in Google Cloud billing. |
| NVIDIA API catalog | No usage or credit endpoint for API keys. |
| GitHub Copilot, Cursor, Windsurf | Their plans' limits are not offered through a public API for a person's account. |
| Ollama and other local runtimes | Nothing is billed; local memory is shown by the resource monitor instead (#560). |
