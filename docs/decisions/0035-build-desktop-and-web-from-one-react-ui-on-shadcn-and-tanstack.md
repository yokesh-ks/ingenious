# 0035. Build desktop and web from one React UI on shadcn and TanStack

- **Status:** Proposed
- **Date:** 2026-12-24
- **PRD:** §2 Product surfaces, §5.1 Shared UI, §5.2, §19, §22
- **Supersedes:** 0025
- **Related:** 0002, 0009, 0010, 0013, 0026, 0031

## Context

ADR 0025 moved the desktop and web app to one Pure-Rust Dioxus UI with
vendored Rust/UI components. The maintainer tested the result on
2026-12-24: the web build looks right, but the desktop build shows
alignment faults in many components (button text sits low), and every
screen the product needs next (agent conversations, tool calls,
approvals, data tables, charts) already exists as maintained React
components on shadcn/ui, while the Rust/UI copies have to be written and
kept up by hand. Epic #731 asks for one brand new React UI built on
shadcn/ui and the TanStack libraries, with the Dioxus frontend removed.

The host, the versioned protocol (`/api/protocol`, the handshake, the
`/ws` event socket) and the one locales catalogue (ADR 0026) stay as
they are. Only the presentation layer changes.

## Decision

- **One React app in `apps/web/`** builds the web app the host serves
  and the view layer the desktop shell loads. Views do not fork per
  platform; machine features go through one platform layer (#747).
- **Stack:** React 19, TypeScript in strict mode, Vite, Tailwind CSS v4,
  shadcn/ui components copied into the app and owned by it, and Lucide
  icons.
- **TanStack:** Router for client-side, type-safe, file-based routes
  (a single-page app, not TanStack Start); Query for every host read and
  write and as the cache that live events update; Table behind one
  shadcn data table used by every table; Form for forms; Virtual for
  long lists.
- **Types:** TypeScript types for the protocol are generated from
  `server/crates/api-types` and checked for drift in CI (#739).
- **Tooling:** Vitest for tests, Oxlint for linting, Biome for
  formatting only, `tsc --noEmit` for the type check. No ESLint and no
  Prettier.
- **Text:** views read the shared `locales/*.json` catalogue by key with
  English fallback, as ADR 0026 requires.
- **Desktop shell:** chosen in its own ADR when #770 starts.

## Alternatives considered

- **Keep Dioxus and fix the desktop layout.** Fixes the faults seen, but
  every agent, table and chart component still has to be written and
  maintained in Rust while the React ecosystem already has them. The
  maintainer chose to move.
- **Next.js with a static export.** Brings a server framework, its
  routing conventions and a build the host does not need; the app is a
  client of the Rust host and has no server rendering to do.
- **TanStack Start in single-page mode.** Adds a server-function layer
  and its build plugin for no gain, since the Rust host is the server.
  TanStack Router alone gives the same routes and type safety.
- **Biome as linter and formatter in one tool (ADR 0002).** Biome stays
  as the formatter; Oxlint lints faster and carries more of the React,
  TypeScript and accessibility rules the app needs.
- **Prettier.** A second formatter would duplicate Biome.

## Consequences

- PRD §5.1 and the stacks table name the React UI (#733), and AGENTS.md
  Principles I and VIII are amended to allow React and TypeScript in the
  desktop and web app (#734).
- ADRs 0002, 0009, 0010 and 0013 described the earlier React app in
  `apps/web/`. Their idea of shadcn components owned by the app and
  folders per feature returns here, with Biome now formatting only.
- `apps/ui/` keeps working until every screen is rebuilt, then it and
  all its crates, scripts and CI jobs are removed (#773). The epic is not
  done until that removal lands.
- New npm dependencies live only in `apps/web/` with its own lockfile;
  each one is listed in the story that adds it (Principle VIII).
