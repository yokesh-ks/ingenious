# packages

Packages that ship outside the host binary and the web app.

| Folder | What it is | PRD |
| --- | --- | --- |
| `launcher/` | The `ingenious` npm package that starts the host (`npx ingenious`) | Appendix A §6.2 |
| `placeholder/` | A reserved npm name that prints "coming soon" | — |
| `usage-providers/` | Usage-provider packages the host loads for the Usage page ([docs/usage/providers.md](../docs/usage/providers.md)) | §14 |

Ingenious 2.0 adds shared packages here, each its own npm project with its
own lockfile, like `launcher/` (PRD Part I §4, §19, §20):

- `agent-client/`: the Rust client for the host's agent event stream
  ([protocol](../docs/protocol/agent-events.md)), for native and WASM. It
  is a member of the `apps/ui` Cargo workspace; test it with
  `cargo test -p agent-client` from `apps/ui` (Epic #418)
- `agent-ui/`: the Dioxus chat components (message list, streaming text,
  user bubble, composer and a live `AgentChat`), fed by `agent-client`.
  `apps/ui` uses them, and the gallery shows them under `message_list`,
  `streaming_text` and `user_bubble`. Test it with `cargo test -p agent-ui`
  from `apps/ui` (Epic #418)
- `agent-bridge/`: `agent-ui` for any web page, built to WASM: a
  `<ingenious-agent>` web component, an iframe embed that a page drives
  with `postMessage`, and an MCP Apps view of a tool result. Build it with
  `./build.sh` and test it with `cargo test -p agent-bridge` from `apps/ui`
  ([README](agent-bridge/README.md), Epic #418)
- `agent-sdk-js/`: a TypeScript SDK for the agent event protocol, for apps
  outside Ingenious only; the shipped app never uses it. Test it with
  `scripts/check-agent-sdk.sh` ([README](agent-sdk-js/README.md), Epic #418)
- `ai-elements/`: Dioxus patterns for an agent at work (`DotMatrix`,
  traces, queues, test results and more), as a crate `apps/ui` uses or
  copied into a project with `ingenious add ai-elements/<pattern>`. Test it
  with `cargo test -p ai-elements` from `apps/ui`
  ([README](ai-elements/README.md), Epic #403)

Rust packages that the host loads (manifests, registry, lockfile) live in
`server/crates/packages/` (Epic #401); the manifest format is in
[docs/packages/manifest.md](../docs/packages/manifest.md), and resolution
and the lockfile in [docs/packages/lockfile.md](../docs/packages/lockfile.md).
