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

## History

Below the accounts, the Usage page shows each account's history for today,
yesterday, the last 7 days and the last 30 days, in the host's time zone.
Each figure is the difference between two stored readings: the last one
before the period and the last one in it. A balance shows how it moved and
its value at both ends; requests, tokens and each model's totals show how
much they grew. A total that went down, as when a provider starts counting
again, shows no figure. When the stored readings start partway through a
period, the page says so.

The breakdown by model needs a provider that reports totals for each model.
Neither built-in provider does yet, so their accounts say so; a package can
add them with `models` (below).

Each account also has a trend chart of the last 7 or 30 days: every meter's
highest reading of each day on a 0 to 100 percent scale, or, for an account
without meters, its first balance as the day's last reading had it. Days
without readings are left as gaps.

## Warnings and alerts

The page's **What needs watching** board lists each account by its fullest
meter. A meter is **burning fast** when, at the rate it rose over the last
three hours (at least 15 minutes of readings), it would reach 100% before its
reset time. This is the one projection the Usage page makes; everything else
shows only what the provider reported. A meter that is rising slowly shows its
rate in points an hour.

When a reading takes a meter past 75%, 90% or 100%, or a meter starts burning
fast, the host adds one Usage alert to the inbox for that reset window. If
notifications are on in Settings, the alert also shows as a system
notification.

When a meter's reset time has passed but the last reading still shows it
full, the board says the reset is due and offers **Check now**. After you
confirm, Ingenious asks only that provider again
(`POST /api/usage/refresh?provider=ID`); once a reading shows the meter
dropped, the board says when the reset was seen.

## Spend caps

Settings → Usage sets daily, weekly and monthly caps in US dollars on what
agent turns cost. Ingenious estimates each model step's cost from the
model's prices when the step ends and adds it up; a step on a model whose
prices are unknown counts as nothing, and local models are free. Days start
at midnight, weeks on Monday and months on the first, in the host's time
zone.

When spend reaches the warning percent of a cap (80% unless changed), one
Usage alert goes to the inbox for that period, and another when the cap is
reached. At a cap, new agent turns are refused with a message saying which
cap and how to go on: either every turn waits until the cap's period resets,
or, if you choose, turns may still run on local or free models. A message
sent to a turn that is already running still reaches it. Raising the cap
lets agents go on at once. The Usage page shows each cap's spend so far.

## Local model memory

When a local runtime is set up (Ollama for now), the Usage page shows this
computer's RAM and any GPU memory, and each installed model with about how
much memory a run needs: the model file plus a fifth more for its context
and half a gigabyte for the runtime. A model fits when that is no more than
the free RAM, or free GPU memory where it is larger; a model the runtime
already holds in memory always fits. Without a GPU only RAM counts. On Apple
silicon the GPU shares system memory.

Ingenious reads RAM from `/proc/meminfo` on Linux, `sysctl` and `vm_stat` on
macOS and `Get-CimInstance` on Windows, and GPU memory from `nvidia-smi`,
every 30 seconds while a runtime is set up (`GET /api/usage/local` reads it
at once). When an agent turn starts on a local model that may not fit, a
Usage alert goes to the inbox, at most once an hour for each model. The run
still starts, since the estimate is rough and the runtime may manage.

## From the command line and as a picture

`ingenious-server usage` prints each account's meters with when they reset,
its balances and counts, and when it was read, as the running host last
read them. `--refresh` asks every provider again first, `--json` prints the
accounts as JSON, and `--host URL` names a host other than the background
host (or `--port` on this machine).

Share card on the Usage page downloads `ingenious-usage.png`
(`GET /api/usage/card.png`): each provider with its meters, how full they
are and when they reset. It never shows an account name, a balance or an
error, so it can be posted anywhere. The card is drawn in English with a
built-in Latin font; other characters show as `?`.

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
| `models` | Optional. `list` points at an array; inside each item, `model` points at the model's name and `requests`, `tokens` and `spent` (at least one) at its running totals. `currency`, an ISO 4217 code, goes with `spent`. A model listed twice is added up. |
| `optional` | On a meter or balance: leave it out when its numbers are missing or null, rather than failing the reading. |

Labels are ids that the Usage page names in the reader's language. It knows
`key_limit` and `token_pass` for meters, and `balance`, `spent`,
`spent_today`, `spent_this_week`, `spent_this_month`, `remaining`, `granted`,
`topped_up`, `cash` and `voucher` for balances. Any other label shows as
written.

A file with a problem is left out, and the host log says why.

`requests`, `tokens` and the `models` figures are running totals, such as
the requests counted since the key was made. The history works out each
period from how much they grew.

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
