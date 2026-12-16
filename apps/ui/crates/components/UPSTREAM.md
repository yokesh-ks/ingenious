# Upstream: Rust/UI

These files are copied from [Rust/UI](https://github.com/rust-ui/ui),
commit `9fc58023ce469c49c5ef8d1c6690e351d8e35c90` (2026-12-08), under the
MIT License (`LICENSE` beside this file). The project owns them now
(PRD §5.1, ADR 0025): change them here, and record each change below so
later upstream fixes can be compared and carried over.

## What was copied

- `src/ui/`: accordion, alert, alert_dialog, avatar, badge, breadcrumb, button, button_group, card, checkbox, collapsible, command, dialog, dropdown_menu, empty, field, hover_card, input, input_group, item, kbd, label, popover, progress, radio_button, radio_button_group, scroll_area, select, separator, sheet, shimmer, skeleton, spinner, status, switch, table, tabs, textarea, toggle_group, tooltip, from `app_crates/registry/src/ui/`.
- `src/hooks/`: use_can_scroll_vertical, use_random, from `app_crates/registry/src/hooks/`.
- `src/demos/`: the 142 demos for those components, from
  `app_crates/registry/src/demos/`, shown on the app's `/gallery` route.

Left out: components that call `web_sys` directly or need extra
JavaScript (toast, theme_toggle and others), since the same code must build
for the desktop and the web; and the right-to-left demo variants, which
come back with the Arabic work (M2).

## Local changes

- `src/ui/mod.rs`, `src/hooks/mod.rs` and `src/demos/mod.rs` list only
  the copied files.
- `src/lib.rs` allows clippy and unused-code lints for the copied code, and
  `cargo fmt` formats the copied files with the workspace settings.
- Avatar demos load `/favicon.svg` in place of images from
  api.dicebear.com, so the gallery makes no third-party requests.
- The design tokens come from `apps/ui/app/tailwind.css` (the project's
  Clan tokens), with Rust/UI's success, warning and info colours mapped to
  proof, gate and up.
- Buttons, the dropdown menu trigger and command items grow to fit their
  text (`min-h-*`, no `whitespace-nowrap`), so a long translation wraps
  instead of being clipped (Multi-Language addendum FR9).
- Icons come from `src/icon.rs`, which hides them from screen readers and
  drops the icons crate's English `<title>`.

## Known gaps

- tw-animate-css is not loaded, so open and close animations do not play
  yet.
