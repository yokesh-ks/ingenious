# /fmt — format all code

Format all code in the working tree.

Steps:
1. `cd apps/web && npx biome check --write .` — format the web SPA (TypeScript, JSON)
2. `cd server && cargo fmt --all` — format the Rust backend

After both complete, report which files were changed (use `git diff --name-only`).
