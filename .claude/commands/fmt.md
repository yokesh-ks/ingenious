# /fmt — format all code

Format all code in the working tree.

Steps:
1. `cd server && cargo fmt --all` — format the Rust backend
2. `cd apps/desktop && cargo fmt --all` — format the Tauri desktop shell
3. `cd apps/web && npm run format` — format the React UI with Biome

After all three complete, report which files were changed (use `git diff --name-only`).
