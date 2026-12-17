# ai-elements

Dioxus 0.7 patterns for showing an agent at work (PRD 2.0 §19.1, §19.2):
the DotMatrix state indicator, the session indicator, the step shape for
traces and chains of thought, the queue, checkpoints, context use, file
trees, questions, suggestions, stack traces and test results. The Ingenious
app draws them from this crate.

You can use them in two ways: depend on the crate, or copy one pattern's
source into your own project with `ingenious add` and change it as you like,
the way shadcn/ui and Rust/UI work.

## Depend on the crate

It is a member of the `apps/ui` Cargo workspace and isn't on crates.io.
From a crate in this repository:

```toml
[dependencies]
ai-elements = { path = "../../packages/ai-elements" }
```

```rust
use ai_elements::{DotMatrix, DotMatrixState};
use dioxus::prelude::*;

fn Thinking() -> Element {
    rsx! { DotMatrix { state: DotMatrixState::Thinking } }
}

let mut dom = VirtualDom::new(Thinking);
dom.rebuild_in_place();
let html = dioxus_ssr::render(&dom);
assert!(html.contains(r#"data-state="thinking""#));
```

Test it from `apps/ui`:

```sh
cargo test -p ai-elements
```

## Copy a pattern in

`ingenious.package.json` names each pattern and the files it copies. With
the package installed, this copies the DotMatrix source and the string
helper it uses into `src/` of the project you run it in:

```sh
ingenious add ai-elements/dot-matrix
```

The package isn't in a package registry yet, so `ingenious install` can't
fetch it today.

| Pattern | Files |
| --- | --- |
| `chain-of-thought` | `src/chain_of_thought.rs`, `src/i18n.rs` |
| `checkpoint` | `src/checkpoint.rs`, `src/i18n.rs` |
| `context` | `src/context.rs`, `src/i18n.rs` |
| `dot-matrix` | `src/dot_matrix.rs`, `src/i18n.rs` |
| `file-tree` | `src/file_tree.rs`, `src/i18n.rs` |
| `queue` | `src/queue.rs`, `src/i18n.rs` |
| `questionnaire` | `src/questionnaire.rs`, `src/i18n.rs` |
| `session-indicator` | `src/session_indicator.rs`, `src/dot_matrix.rs`, `src/i18n.rs` |
| `stack-trace` | `src/stack_trace.rs`, `src/ansi.rs`, `src/i18n.rs` |
| `suggestion` | `src/suggestion.rs`, `src/i18n.rs` |
| `test-results` | `src/test_results.rs`, `src/ansi.rs`, `src/i18n.rs` |
| `trace` | `src/trace.rs` |

Patterns that share a file, like `src/i18n.rs`, can be added one after
another: a file already there with the same contents isn't in the way. A
file you have changed is replaced only with `--force`.

The copied files refer to each other from the crate root, so declare each
one there, for example:

```rust,ignore
mod dot_matrix;
mod i18n;
```

They need these crates in your `Cargo.toml`:

- `dioxus` 0.7 and `tw_merge`, for every pattern.
- `i18n` from `apps/ui/crates/i18n`, for the strings in the Ingenious
  catalogues (`locales/`). The app chooses the language by providing a
  `Signal<&'static str>` context; without one the text is English.
- `components` from `apps/ui/crates/components`, for the icons in the
  patterns that show them.
- `protocol` from `apps/ui/crates/protocol` and
  [`agent-ui`](../agent-ui/README.md), for `questionnaire`.

## Styles

The patterns use Tailwind classes on the Ingenious design tokens, so your
stylesheet has to scan their source, wherever it is:

```css
@import "tailwindcss";
@source "../../packages/ai-elements/src/**/*.rs";
```

`agent_ui::tokens::css()` writes the tokens for both themes.

## Licence

Apache-2.0. Each source file starts with its SPDX licence line, which
`ingenious add` keeps.
