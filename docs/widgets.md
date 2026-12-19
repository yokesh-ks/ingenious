# Answer widgets

An answer can show a small card above its text: a calculation, the weather
now, or a stock's latest price. The agent asks for one with its `widget`
tool (in the `chat` toolset), and the card is drawn from the tool's typed
result in `meta.widget` (`Widget` in `api-types`).

| Widget | Where the data comes from | Needs |
| --- | --- | --- |
| Calculator | Worked out on this machine | Nothing |
| Weather | [Open-Meteo](https://open-meteo.com) geocoding and forecast | Turned on in Settings → Widgets |
| Stock | [Alpha Vantage](https://www.alphavantage.co) `GLOBAL_QUOTE` | An Alpha Vantage key in Settings → Widgets |

When a provider is not set, the tool returns an `unavailable` widget and the
card says so, pointing to Settings → Widgets. The agent then answers without
the figure rather than guessing it.

## The calculator

Expressions take `+ - * / % ^`, brackets, `pi`, `e`, and `sqrt`, `abs`,
`ln`, `log`, `sin`, `cos`, `tan`, `round`, `floor` and `ceil`. `×`, `÷` and
`−` are read as their ASCII forms, and commas between digits are thousands
separators. Expressions are at most 200 characters.

## Settings

`GET /api/settings/widgets` returns `WidgetSettings`: whether weather is on,
and the last four characters of the saved stock key, if any.

`PUT /api/settings/widgets` takes `SaveWidgetSettings`. Leave
`stock_api_key` out to keep the saved key, send an empty string to remove
it, or send a new key (letters and digits only, else `widget_key_invalid`).
The key is kept in the secret store with the provider keys and never
returned.

The place asked about is sent to Open-Meteo, and the stock symbol and key
to Alpha Vantage; nothing else from the session is sent.
