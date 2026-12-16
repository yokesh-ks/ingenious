//! A unified diff, one row per line, added lines green and removed red.

use dioxus::prelude::*;

use crate::i18n::t;

/// What a line of a unified diff is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Header,
    Hunk,
    Added,
    Removed,
    Context,
    Meta,
}

impl LineKind {
    pub fn of(line: &str) -> Self {
        if line.starts_with("+++ ") || line.starts_with("--- ") {
            Self::Header
        } else if line.starts_with("@@") {
            Self::Hunk
        } else if line.starts_with('+') {
            Self::Added
        } else if line.starts_with('-') {
            Self::Removed
        } else if line.starts_with('\\') {
            Self::Meta
        } else {
            Self::Context
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Hunk => "hunk",
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Context => "context",
            Self::Meta => "meta",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Self::Header => "text-muted-foreground font-semibold",
            Self::Hunk => "text-sky-700 dark:text-sky-400 bg-sky-500/10",
            Self::Added => "text-green-800 dark:text-green-300 bg-green-500/15",
            Self::Removed => "text-red-800 dark:text-red-300 bg-red-500/15",
            Self::Context => "text-foreground",
            Self::Meta => "text-muted-foreground italic",
        }
    }
}

#[component]
pub fn DiffView(diff: String) -> Element {
    let mut lines: Vec<&str> = diff.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    if lines.is_empty() {
        return rsx! {
            p { class: "text-xs text-muted-foreground", {t("git.diffView.noChanges")} }
        };
    }
    rsx! {
        pre { class: "overflow-x-auto rounded-md border font-mono text-xs leading-relaxed",
            for (index, line) in lines.into_iter().enumerate() {
                div {
                    key: "{index}",
                    "data-testid": "diff-line",
                    "data-kind": LineKind::of(line).name(),
                    class: "px-2 whitespace-pre {LineKind::of(line).class()}",
                    "{line}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LineKind;

    #[test]
    fn lines_are_sorted_by_their_first_characters() {
        assert_eq!(LineKind::of("+++ b/a"), LineKind::Header);
        assert_eq!(LineKind::of("@@ -1 +1 @@"), LineKind::Hunk);
        assert_eq!(LineKind::of("+x"), LineKind::Added);
        assert_eq!(LineKind::of("-x"), LineKind::Removed);
        assert_eq!(LineKind::of("\\ No newline"), LineKind::Meta);
        assert_eq!(LineKind::of(" x"), LineKind::Context);
    }
}
