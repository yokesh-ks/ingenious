//! Terminal (PRD 2.0 §19.1, Issue #442): a shell command and its output as
//! a terminal shows it, with stderr marked, earlier lines counted, the exit
//! code when it failed and colour codes taken out.

use std::borrow::Cow;

use dioxus::prelude::*;

use crate::i18n::{t, tf};
use crate::views::copy_button::CopyButton;

/// `text` without ANSI escape sequences.
pub fn strip_ansi(text: &str) -> Cow<'_, str> {
    if !text.contains('\u{1b}') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('[') => {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                chars.next();
                while let Some(c) = chars.next() {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {
                chars.next();
            }
        }
    }
    Cow::Owned(out)
}

/// One output line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalLine {
    pub text: String,
    pub stderr: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Running,
    Done,
    Failed,
}

#[component]
pub fn Terminal(
    command: String,
    cwd: Option<String>,
    lines: Vec<TerminalLine>,
    state: RunState,
    #[props(default)] hidden_lines: usize,
    exit_code: Option<i32>,
    /// What to show instead of output when the command never started.
    error: Option<String>,
) -> Element {
    let (label, dot) = match state {
        RunState::Running => (
            t("chat.bashCard.running"),
            "animate-pulse bg-muted-foreground/50",
        ),
        RunState::Failed => (t("chat.bashCard.failed"), "bg-red-500"),
        RunState::Done => (t("common.done"), "bg-green-500"),
    };
    rsx! {
        div {
            "data-slot": "terminal",
            class: "rounded-2xl bg-muted/50 font-mono text-[11px] leading-4",
            div { class: "flex items-center gap-2 px-3.5 py-2.5",
                span { aria_hidden: "true", class: "size-2.5 shrink-0 rounded-full {dot}" }
                span { "data-testid": "run-state", class: "sr-only", "{label}" }
                div { class: "flex min-w-0 flex-1 items-baseline gap-2",
                    if let Some(cwd) = cwd {
                        span { class: "shrink-0 text-muted-foreground", "{cwd}" }
                    }
                    span { "data-testid": "shell-command", class: "truncate", "{command}" }
                }
                CopyButton { text: command.clone() }
            }
            if let Some(error) = error {
                p { class: "px-3.5 pb-3 pl-[30px] text-destructive", "{error}" }
            } else {
                div { class: "max-h-56 overflow-auto px-3.5 pb-3 pl-[30px]",
                    if hidden_lines > 0 {
                        p { class: "mb-1 text-muted-foreground",
                            {tf("chat.bashCard.earlierLinesNotShown", &[("hiddenLines", &hidden_lines.to_string())])}
                        }
                    }
                    if !lines.is_empty() {
                        div { "data-testid": "shell-output", class: "whitespace-pre",
                            for (i, line) in lines.iter().enumerate() {
                                div {
                                    key: "{i}",
                                    "data-stream": if line.stderr { "stderr" } else { "stdout" },
                                    class: if line.stderr { "text-amber-600 dark:text-amber-400" } else { "" },
                                    {strip_ansi(&line.text).into_owned()}
                                }
                            }
                        }
                    } else if state != RunState::Running {
                        p { class: "text-muted-foreground", {t("chat.bashCard.noOutput")} }
                    }
                    if let Some(code) = exit_code.filter(|code| *code != 0) {
                        p { class: "mt-1 font-medium text-destructive",
                            {tf("chat.bashCard.exitCode", &[("exitCode", &code.to_string())])}
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_codes_are_taken_out() {
        assert_eq!(strip_ansi("\u{1b}[32mok\u{1b}[0m done"), "ok done");
        assert_eq!(strip_ansi("\u{1b}]0;title\u{7}after"), "after");
        assert!(matches!(strip_ansi("plain"), Cow::Borrowed("plain")));
    }
}
