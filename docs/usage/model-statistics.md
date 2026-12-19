# Model statistics

The Usage page's **Model statistics** table shows, for each model used in
the last 7 or 30 days: how many calls went to it, the tokens in and out,
the average latency (from a step's start to its settled reply) and the
average time to the first token. Models that run on this computer through
Ollama are marked **Local**.

Every model call is recorded as its step ends, with the provider and
model the session was using. A conversation summary counts as a call too,
with its tokens and no latency. Calls are kept for 31 days, then dropped.

Figures come only from what providers report: a call whose provider sent
no usage counts as a call with no tokens, and latency is left out of the
average for calls that did not measure it.

## API

`GET /api/stats/models?days=7` (or `30`) returns `ModelStats`: the period
and one `ModelStat` per provider and model, the most used first. Any other
number of days is refused with 400 `stats_days_invalid`. A paired device
needs its Usage capability to read it.
