# /fmt — format all code

Format all code in the working tree.

Steps:
1. `cd server && cargo fmt --all` — format the Rust backend
2. `cd apps/ui && cargo fmt --all` — format the shared Pure-Rust UI

After both complete, report which files were changed (use `git diff --name-only`).
