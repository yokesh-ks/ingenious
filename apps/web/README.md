# apps/web — the Ingenious desktop and web UI

One React app that the host serves as the web app and that the desktop
shell loads (ADR
[0035](../../docs/decisions/0035-build-desktop-and-web-from-one-react-ui-on-shadcn-and-tanstack.md),
Epic #731). It replaced the earlier Rust UI (ADR 0025), which #773 removed. The desktop
shell is the Tauri app in `apps/desktop/` (ADR
[0036](../../docs/decisions/0036-run-the-desktop-app-in-a-tauri-shell.md)).

## Stack

React 19, TypeScript (strict), Vite, Tailwind CSS v4, shadcn/ui
components owned in `src/components/ui/`, Lucide icons, and the TanStack
libraries: Router, Query, Table, Form and Virtual. The design tokens come
from [`docs/design/app/`](../../docs/design/app/README.md) and interface
text from [`locales/`](../../locales).

## Commands

```sh
npm ci
npm run dev           # Vite on :5173, proxying /api and /ws to the host on :3000
npm run build         # type check, then build into dist/
npm run lint          # Oxlint
npm run format:check  # Biome (formatting only); `npm run format` to write
npm run typecheck     # tsc
npm test              # Vitest
```

Start the host with `cd server && cargo run -p ingenious-server` for
screens that need data. Set `INGENIOUS_HOST` to proxy to another host.

This folder is its own npm project with its own lockfile; there is no
root workspace.
