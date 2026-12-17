// SPDX-License-Identifier: Apache-2.0
//! Stack Trace (PRD 2.0 §19.1, Issue #442): an error's message and its
//! frames, read from Rust panics and backtraces, Python tracebacks and
//! JavaScript stacks, with the frames folded behind the message.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::{t, tn};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub function: Option<String>,
    pub file: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

impl Frame {
    /// `file:line:column`, as far as it is known.
    pub fn place(&self) -> String {
        match (self.line, self.column) {
            (Some(line), Some(column)) => format!("{}:{line}:{column}", self.file),
            (Some(line), None) => format!("{}:{line}", self.file),
            _ => self.file.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackTrace {
    pub message: String,
    pub frames: Vec<Frame>,
}

/// `path:line[:column]` split apart, when the last parts are numbers.
fn split_place(place: &str) -> Option<(String, Option<u32>, Option<u32>)> {
    let mut parts = place.rsplitn(3, ':');
    let last = parts.next()?;
    let middle = parts.next()?;
    match (middle.parse::<u32>(), last.parse::<u32>()) {
        (Ok(line), Ok(column)) => Some((parts.next()?.to_owned(), Some(line), Some(column))),
        (Err(_), Ok(line)) => {
            let file = match parts.next() {
                Some(first) => format!("{first}:{middle}"),
                None => middle.to_owned(),
            };
            Some((file, Some(line), None))
        }
        _ => None,
    }
}

fn javascript_frame(line: &str) -> Option<Frame> {
    let rest = line.trim().strip_prefix("at ")?;
    let (function, place) = match rest.rsplit_once(" (") {
        Some((function, place)) => (Some(function.to_owned()), place.trim_end_matches(')')),
        None => (None, rest),
    };
    let (file, line, column) = split_place(place)?;
    Some(Frame {
        function,
        file,
        line,
        column,
    })
}

fn python_frame(line: &str) -> Option<Frame> {
    // `  File "demo_app.py", line 3, in main`
    let rest = line.trim().strip_prefix("File \"")?;
    let (file, rest) = rest.split_once('"')?;
    let number = rest
        .split("line ")
        .nth(1)?
        .split(',')
        .next()?
        .trim()
        .parse()
        .ok();
    let function = rest.split(", in ").nth(1).map(|f| f.trim().to_owned());
    Some(Frame {
        function,
        file: file.to_owned(),
        line: number,
        column: None,
    })
}

/// A stack trace in `text`, or `None` when it holds none.
pub fn parse(text: &str) -> Option<StackTrace> {
    let lines: Vec<String> = text
        .lines()
        .map(|line| crate::ansi::strip_ansi(line).into_owned())
        .collect();
    // Rust: `thread 'main' panicked at src/main.rs:4:5:` then the message,
    // and in a backtrace `  3: name` followed by `at path:line:col`.
    if let Some(at) = lines.iter().position(|l| l.contains("panicked at ")) {
        let head = &lines[at];
        let place = head
            .split("panicked at ")
            .nth(1)
            .unwrap_or("")
            .trim_end_matches(':');
        let (place, inline_message) = match place.split_once(":\n") {
            Some((p, m)) => (p, Some(m)),
            None => match place.split_once(": ") {
                Some((p, m)) if split_place(p).is_some() => (p, Some(m)),
                _ => (place, None),
            },
        };
        let message = inline_message
            .map(str::to_owned)
            .or_else(|| lines.get(at + 1).map(|m| m.trim().to_owned()))
            .unwrap_or_default();
        let mut frames = Vec::new();
        if let Some((file, line, column)) = split_place(place.trim_matches('\'')) {
            frames.push(Frame {
                function: None,
                file,
                line,
                column,
            });
        }
        let mut function = None;
        for line in &lines[at + 1..] {
            let trimmed = line.trim();
            if let Some((number, name)) = trimmed.split_once(": ")
                && number.chars().all(|c| c.is_ascii_digit())
                && !number.is_empty()
            {
                function = Some(name.to_owned());
            } else if let Some(place) = trimmed.strip_prefix("at ")
                && let Some((file, line, column)) = split_place(place)
            {
                frames.push(Frame {
                    function: function.take(),
                    file,
                    line,
                    column,
                });
            }
        }
        return Some(StackTrace { message, frames });
    }
    // Python: frames follow `Traceback (most recent call last):`, and the
    // message is the last line.
    if let Some(at) = lines
        .iter()
        .position(|l| l.starts_with("Traceback (most recent call last)"))
    {
        let frames: Vec<Frame> = lines[at..].iter().filter_map(|l| python_frame(l)).collect();
        let message = lines[at..]
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty() && !l.starts_with(' '))
            .cloned()
            .unwrap_or_default();
        return (!frames.is_empty()).then_some(StackTrace { message, frames });
    }
    // JavaScript: the message, then `    at fn (file:line:col)` lines.
    let first = lines.iter().position(|l| javascript_frame(l).is_some())?;
    let frames: Vec<Frame> = lines[first..]
        .iter()
        .map_while(|l| javascript_frame(l))
        .collect();
    let message = lines[..first]
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_owned())
        .unwrap_or_default();
    Some(StackTrace { message, frames })
}

#[component]
pub fn StackTraceView(trace: StackTrace, #[props(default)] open: bool) -> Element {
    let mut open = use_signal(|| open);
    let count = trace.frames.len();
    let toggle = if open() {
        t("aiElements.stackTrace.hideFrames")
    } else {
        tn("aiElements.stackTrace.showFrames", count as i64, &[])
    };
    rsx! {
        div {
            "data-slot": "stack-trace",
            class: "flex flex-col gap-1.5 rounded-2xl border border-destructive/30 bg-destructive/5 px-3.5 py-2.5 text-xs",
            div { class: "flex items-start gap-2",
                Icon { icon: IconType::CircleAlert, class: "mt-0.5 size-3.5 shrink-0 text-destructive" }
                p { class: "min-w-0 flex-1 font-mono break-words text-destructive", "{trace.message}" }
            }
            if count > 0 {
                button {
                    r#type: "button",
                    aria_expanded: if open() { "true" } else { "false" },
                    class: "self-start text-muted-foreground hover:text-foreground",
                    onclick: move |_| open.set(!open()),
                    "{toggle}"
                }
            }
            if open() {
                ol { class: "flex flex-col gap-0.5 pl-5 font-mono text-[11px]",
                    for (i, frame) in trace.frames.iter().enumerate() {
                        li { key: "{i}", class: "flex min-w-0 gap-2",
                            if let Some(function) = &frame.function {
                                span { class: "truncate", "{function}" }
                            }
                            span { class: "shrink-0 text-muted-foreground", "{frame.place()}" }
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
    fn a_rust_panic_and_its_backtrace_are_read() {
        let text = "thread 'main' panicked at src/main.rs:4:5:\nindex out of bounds\nstack backtrace:\n   0: app::run\n             at ./src/lib.rs:10:9\n   1: main\n             at ./src/main.rs:4:5\n";
        let trace = parse(text).unwrap();
        assert_eq!(trace.message, "index out of bounds");
        assert_eq!(trace.frames[0].place(), "src/main.rs:4:5");
        assert_eq!(trace.frames[1].function.as_deref(), Some("app::run"));
        assert_eq!(trace.frames[1].place(), "./src/lib.rs:10:9");
        assert_eq!(trace.frames.len(), 3);
    }

    #[test]
    fn a_python_traceback_is_read() {
        let text = "Traceback (most recent call last):\n  File \"demo_app.py\", line 3, in <module>\n    main()\n  File \"demo_app.py\", line 2, in main\n    1 / 0\nZeroDivisionError: division by zero\n";
        let trace = parse(text).unwrap();
        assert_eq!(trace.message, "ZeroDivisionError: division by zero");
        assert_eq!(trace.frames.len(), 2);
        assert_eq!(trace.frames[1].function.as_deref(), Some("main"));
        assert_eq!(trace.frames[1].place(), "demo_app.py:2");
    }

    #[test]
    fn a_javascript_stack_is_read() {
        let text = "TypeError: x is undefined\n    at run (/app/src/index.js:12:7)\n    at /app/src/main.js:3:1\n";
        let trace = parse(text).unwrap();
        assert_eq!(trace.message, "TypeError: x is undefined");
        assert_eq!(trace.frames[0].function.as_deref(), Some("run"));
        assert_eq!(trace.frames[1].place(), "/app/src/main.js:3:1");
    }

    #[test]
    fn plain_text_has_no_stack() {
        assert_eq!(parse("all good\nnothing to see"), None);
    }
}
