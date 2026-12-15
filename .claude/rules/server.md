---
paths: ["server/**"]
---

# Server rules

Rust Cargo workspace: `ingenious-server` binary + crates: `api-types`, `db`, `services`, `agent`, `git`, `utils`.

Commands:
- Format: `cd server && cargo fmt --all`
- Lint: `cd server && cargo clippy --workspace --all-targets`
- Tests: `cd server && cargo test --workspace`
- Build: `cd server && cargo build --workspace`

<important if="you are about to change server/crates/api-types/ or any type in the api-types crate">
After changing api-types, regenerate the TypeScript types or the build CI will fail:
`cd server && UPDATE_API_TYPES=1 cargo test -p api-types`
Commit the updated `apps/web/src/api/types.ts` in the same PR.
</important>

<important if="clippy reports warnings">
The build CI runs clippy with `--deny warnings`. Every warning is a build failure. Fix all clippy warnings before opening a PR.
</important>

ADR: 0003 (Cargo workspace).
