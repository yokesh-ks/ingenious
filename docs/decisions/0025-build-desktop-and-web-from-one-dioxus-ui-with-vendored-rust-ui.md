# 0025. Build desktop and web from one Dioxus UI with vendored Rust/UI

- **Status:** Superseded by 0035
- **Date:** 2026-12-16
- **PRD:** §2 Product surfaces, §5.1 Shared Pure-Rust UI, §19, §20
- **Supersedes:** 0002, 0009, 0010, 0011, 0013

## Context

The maintainer's Pure-Rust UI addendum to the PRD asks for one shared UI
codebase for the desktop app and the web app, with no React, TypeScript,
Vite or other JavaScript application code in either shipped app. Today
the web UI is a React and TypeScript app in `apps/web/` (ADRs 0002, 0009,
0010 and 0011), and the PRD planned a separate desktop shell around it.
AGENTS.md Principles I and VIII were amended to 3.0.0 for this change.

The UI has to build for two targets from the same views, speak one
versioned protocol to a local or paired host, keep the UI thread free of
I/O, and own its component source so upstream changes are taken on
deliberately.

## Decision

- Build the UI with Dioxus 0.7 in fullstack mode, in a new Cargo
  workspace under `apps/ui/`. The same crate builds for the web as
  WebAssembly and for the desktop as a native webview with the Dioxus CLI
  (`dx`).
- Take components from Rust/UI, a copy-in, shadcn-inspired registry for
  Dioxus (MIT). Copied components are vendored under `apps/ui/`, keep
  their licence beside them and are recorded in `NOTICE` (Principle V).
  They are pinned and changed in our tree, not pulled as an opaque crate.
- Style with Tailwind CSS v4 and `tw_merge`, using Ingenious design tokens
  carried over from the current theme. Node.js is used only to run the
  Tailwind build.
- Use Lucide icons for Dioxus.
- The UI depends only on a protocol crate (the versioned host protocol)
  and on platform capability traits. Desktop and web implement the traits
  and pick the transport; views do not branch on platform.
- Organize `apps/ui/src/` by feature, matching the nine SideRail features,
  with shared components and the vendored Rust/UI primitives in their own
  folders (replacing ADR 0009's layout for `apps/web/src`).
- Keep `apps/web/` working until the Dioxus UI reaches parity, then remove
  it (Epic #615). Library choices that replace a React dependency
  (Markdown and highlighting, the terminal, document previews) are made in
  their own ADRs, which supersede ADRs 0013, 0007 and 0015 as they land.

## Alternatives considered

### Keep the React web app and wrap it in a desktop shell

- Pros: no rewrite; the current app and its tests keep working.
- Cons: two languages in the UI path, JavaScript in the shipped apps and
  a shell that duplicates platform glue.
- Rejected because: the addendum requires a Pure-Rust UI with no
  JavaScript application code in the shipped desktop or web app.

### Leptos for the web and a separate native toolkit for the desktop

- Pros: Leptos has fine-grained reactivity and a mature web story.
- Cons: two UI codebases, or a second toolkit for the desktop; no copy-in
  component registry that matches the addendum.
- Rejected because: the addendum asks for one UI crate for both targets,
  and Dioxus builds both from the same views.

### A native-only Rust toolkit (for example egui or iced) for both

- Pros: no webview and no CSS.
- Cons: weak WebAssembly accessibility and text rendering in the browser,
  and no Tailwind or shadcn-style component system to carry the current
  design over.
- Rejected because: the web app must stay accessible and look the same as
  the desktop app.

## Consequences

- Each existing web feature is rebuilt in Dioxus (Epic #615 stories), and
  the React-based stories now point at `apps/ui/`.
- New crates (dioxus, tw_merge, the Lucide icon crate and any Rust/UI
  dependencies) are recorded with this ADR as the reason (Principle VIII).
- The transport crate (#618) adds `futures`, `reqwest` and
  `tokio-tungstenite`, which the host already uses, and on the web only
  the browser bindings Dioxus already pulls in (`web-sys`, `wasm-bindgen`,
  `gloo-timers`). The simpler `gloo-net` socket was tried and rejected: it
  drops its handlers before the socket's close event fires, which throws
  after every reconnect.
- The platform crate (#619) adds `notify-rust` for desktop notifications:
  the webview's own notification API does not reach the system on macOS
  or Linux, and the alternative of calling each system's command-line
  notifier means three code paths and quoting user text into scripts.
  `rfd` and the tray icon crate come with Dioxus desktop already;
  `dioxus-ssr` (tests only) renders views against fake capabilities.
- The components crate (#620) copies Rust/UI and its upstream demos under
  the MIT License, and adds `strum`, which the copied components use to
  name their variants. It is the version already in the lock file.
- CI gains the Rust UI checks, including WebAssembly and desktop builds.
- Both Rust workspaces run `cargo deny`, `cargo audit`, `cargo nextest`
  and `typos` (#637). These are tools on the build machine, not
  dependencies of the shipped apps. Server crates are marked
  `publish = false` so cargo deny treats their path dependencies as
  private.
- Optional JS/TS SDKs for external developers stay outside the shipped
  apps (PRD §20).
