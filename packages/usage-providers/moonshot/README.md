# Moonshot AI (Kimi) usage

Shows the Kimi API account's available balance and how much of it is cash
and how much vouchers.

It asks `GET https://api.moonshot.ai/v1/users/me/balance` with the key of a
custom model provider whose id is `moonshot` and whose base URL is
`https://api.moonshot.ai/v1` (Settings → Providers → Add provider). Keys from
platform.kimi.ai only work on api.moonshot.ai. See
[docs/usage/providers.md](../../../docs/usage/providers.md).
