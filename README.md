# Ingenious

**Ingenious code, proven.**

A web-native coding harness — engineers open a project in the browser, give
an AI coding agent a task, watch and steer its work live, review the
changes, and commit them.

---

Part of the [InGeniousClan](https://www.ingeniousclan.com/) ecosystem.

## Run it

- `./dev-start.sh` starts the host and the React app's Vite dev server
  with hot reload, and opens it in your browser.
- `scripts/build-ui-web.sh` builds the React app into `apps/web/dist`.
- `cd server && cargo run --bin ingenious-server` then serves that bundle
  and the API on <http://127.0.0.1:3000>, deep links included.

## Show an agent in your own app

The host streams each agent run over the
[agent event protocol](docs/protocol/agent-events.md). These packages read
it:

- [agent-ui](packages/agent-ui/README.md): Dioxus components for the chat
- [agent-client](packages/agent-client/README.md): the Rust client behind them
- [agent-bridge](packages/agent-bridge/README.md): a web component, an
  iframe embed and an MCP Apps view, for any web page
- [agent-sdk-js](packages/agent-sdk-js/README.md): a TypeScript SDK for
  apps outside Ingenious
- [ai-elements](packages/ai-elements/README.md): Dioxus patterns such as
  DotMatrix, to depend on or copy in with `ingenious add`

[packages/README.md](packages/README.md) lists every package.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, workflow and guidelines.

## License

Ingenious is licensed under the [Apache License 2.0](LICENSE). See
[NOTICE](NOTICE) for third-party material included in this repository.
