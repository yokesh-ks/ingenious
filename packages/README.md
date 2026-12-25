# packages

Packages that ship outside the host binary and the web app.

| Folder | What it is | PRD |
| --- | --- | --- |
| `launcher/` | The `ingenious` npm package that starts the host (`npx ingenious`) | Appendix A §6.2 |
| `placeholder/` | A reserved npm name that prints "coming soon" | — |
| `usage-providers/` | Usage-provider packages the host loads for the Usage page ([docs/usage/providers.md](../docs/usage/providers.md)) | §14 |

Ingenious 2.0 adds shared packages here, each its own npm project with its
own lockfile, like `launcher/` (PRD Part I §4, §19, §20):

- `agent-sdk-js/`: a TypeScript SDK for the agent event protocol, for apps
  outside Ingenious only; the shipped app never uses it. Test it with
  `scripts/check-agent-sdk.sh` ([README](agent-sdk-js/README.md), Epic #418)

Rust packages that the host loads (manifests, registry, lockfile) live in
`server/crates/packages/` (Epic #401); the manifest format is in
[docs/packages/manifest.md](../docs/packages/manifest.md), and resolution
and the lockfile in [docs/packages/lockfile.md](../docs/packages/lockfile.md).
