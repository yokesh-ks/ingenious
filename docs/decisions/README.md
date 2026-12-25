# Architecture decision records

Each significant technical decision for Forge is recorded here as a
numbered ADR: its context, the alternatives considered and its
consequences. Accepted ADRs are never rewritten; a changed decision gets a
new ADR that supersedes the old one. See
[0001](0001-record-architecture-decisions.md) for the format and rules.

| # | Title | Status | Date |
| --- | --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted | 2026-10-31 |
| [0002](0002-shadcn-tailwind-web-ui.md) | Adopt Tailwind CSS and Shadcn UI for the web frontend | Superseded by 0025 | 2026-11-02 |
| [0003](0003-server-cargo-workspace.md) | Split the Rust server into a Cargo workspace by PRD module | Proposed | 2026-11-02 |
| [0004](0004-model-client-and-typed-api.md) | Call model providers over HTTP with reqwest and generate the typed API with ts-rs | Proposed | 2026-11-02 |
| [0005](0005-session-log-on-disk.md) | Persist each session as an append-only JSON Lines log | Proposed | 2026-11-03 |
| [0006](0006-os-sandbox-for-shell-commands.md) | Confine shell commands with sandbox-exec on macOS and bubblewrap on Linux | Accepted | 2026-11-04 |
| [0007](0007-pty-terminal.md) | Run the workspace terminal on a server PTY and render it with xterm.js | Proposed | 2026-11-04 |
| [0008](0008-encrypt-stored-secrets.md) | Encrypt stored secrets with AES-256-GCM and a local key file | Proposed | 2026-11-04 |
| [0009](0009-feature-based-web-ui-structure.md) | Organize `apps/web/src` by feature instead of by file type | Superseded by 0025 | 2026-11-06 |
| [0010](0010-full-shadcn-component-catalog.md) | Pre-install the full Shadcn component catalog | Superseded by 0025 | 2026-11-06 |
| [0011](0011-use-the-radix-vega-shadcn-preset.md) | Use the radix-vega Shadcn preset and its dependencies | Superseded by 0025 | 2026-11-07 |
| [0012](0012-record-timing-steps-and-usage-in-the-session-log.md) | Record timing, model steps and token usage in the session log | Accepted | 2026-11-07 |
| [0013](0013-render-markdown-with-react-markdown-and-shiki.md) | Render Markdown with react-markdown, remark-gfm and Shiki | Superseded by 0025 | 2026-11-07 |
| [0014](0014-search-files-with-ignore-globset-and-regex.md) | Search files with ignore, globset and regex; strip HTML in-house | Proposed | 2026-11-07 |
| [0015](0015-preview-documents-with-pdfjs-fortunesheet-and-a-libreoffice-kit.md) | Preview documents with PDF.js, FortuneSheet and a LibreOffice kit | Superseded by 0027 | 2026-11-08 |
| [0016](0016-rename-the-product-to-ingenious.md) | Rename the product to Ingenious | Proposed | 2026-12-02 |
| [0017](0017-drive-the-browser-over-cdp-with-tokio-tungstenite.md) | Drive the browser over the DevTools Protocol with tokio-tungstenite | Proposed | 2026-12-08 |
| [0018](0018-ship-a-model-catalog-derived-from-litellm.md) | Ship a model catalog derived from LiteLLM's model list | Proposed | 2026-12-15 |
| [0019](0019-connect-mcp-servers-with-a-hand-written-json-rpc-client.md) | Connect MCP servers with a hand-written JSON-RPC client | Proposed | 2026-12-15 |
| [0020](0020-load-plugins-from-a-folder-as-programs-the-agent-runs.md) | Load plugins from a folder as programs the agent runs | Proposed | 2026-12-15 |
| [0021](0021-run-hooks-from-a-json-file-through-the-sandboxed-shell.md) | Run hooks from a JSON file through the sandboxed shell | Proposed | 2026-12-15 |
| [0022](0022-write-slide-decks-with-a-dependency-free-node-script.md) | Write slide decks with a dependency-free Node script | Proposed | 2026-12-15 |
| [0023](0023-run-remote-sessions-on-an-ingenious-server-over-an-ssh-tunnel.md) | Run remote sessions on an Ingenious server over an SSH tunnel | Proposed | 2026-12-16 |
| [0024](0024-reach-the-users-browser-over-cdp-with-a-tab-allow-list.md) | Reach the user's browser over the DevTools Protocol with a tab allow-list | Proposed | 2026-12-16 |
| [0025](0025-build-desktop-and-web-from-one-dioxus-ui-with-vendored-rust-ui.md) | Build desktop and web from one Dioxus UI with vendored Rust/UI | Superseded by 0035 | 2026-12-16 |
| [0026](0026-localize-every-surface-from-one-json-catalogue-with-english-fallback.md) | Localize every surface from one JSON catalogue with English fallback | Proposed | 2026-12-16 |
| [0027](0027-draw-document-previews-on-the-host-with-hayro-and-calamine.md) | Draw document previews on the host with hayro and calamine | Proposed | 2026-12-16 |
| [0028](0028-keep-secrets-in-the-os-keychain-with-the-encrypted-store-as-fallback.md) | Keep secrets in the OS keychain with the encrypted store as fallback | Proposed | 2026-12-17 |
| [0029](0029-render-chat-maths-as-mathml-with-math-core.md) | Render chat maths as MathML with math-core | Proposed | 2026-12-17 |
| [0030](0030-index-repositories-with-line-patterns-not-a-parser.md) | Index repositories with line patterns, not a parser | Proposed | 2026-12-17 |
| [0031](0031-build-the-chrome-extension-with-typescript-and-no-framework.md) | Build the Chrome extension with TypeScript and no framework | Proposed | 2026-12-17 |
| [0032](0032-build-the-website-with-astro-static-pages-and-the-shared-tokens.md) | Build the website with Astro static pages and the shared tokens | Proposed | 2026-12-17 |
| [0033](0033-build-the-android-app-with-compose-on-a-plain-kotlin-core.md) | Build the Android app with Compose on a plain Kotlin core | Proposed | 2026-12-18 |
| [0034](0034-render-the-docs-route-with-fumadocs.md) | Render the /docs route with Fumadocs | Proposed | 2026-12-19 |
| [0035](0035-build-desktop-and-web-from-one-react-ui-on-shadcn-and-tanstack.md) | Build desktop and web from one React UI on shadcn and TanStack | Proposed | 2026-12-24 |
| [0036](0036-run-the-desktop-app-in-a-tauri-shell.md) | Run the desktop app in a Tauri shell | Proposed | 2026-12-25 |
