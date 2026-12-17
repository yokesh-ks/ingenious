//! Views never block while they draw (Issue #633, PRD addendum §3: render
//! performs no I/O). Reading from the host is async, so a view can only
//! reach it from `use_resource` or `spawn`; this check fails when view
//! code calls a blocking file, network, process or sleep API, or blocks
//! on a future, anywhere a render could reach it. Platform answers that
//! need the machine live in the `platform` crate, off the view's thread.
//!
//! Test modules are left out: they may block on a fake. A line that must
//! block (none today) is marked `// render: allowed` on the line above.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Calls that wait on the disk, the network, a process or a clock.
const BLOCKING: [&str; 14] = [
    "std::fs::",
    "fs::read",
    "fs::write",
    "File::open",
    "File::create",
    "std::net::",
    "std::process::",
    "Command::new",
    "thread::sleep",
    "block_on(",
    ".blocking_",
    "std::io::stdin",
    "reqwest::blocking",
    ".join().unwrap()",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The blocking calls in `source`, as `(line number, call)`, leaving out
/// comments, test modules and lines marked as allowed.
fn blocking_calls(source: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    let mut allowed = false;
    for (i, line) in source.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with("#[cfg(test)]") {
            break;
        }
        if code.starts_with("//") {
            allowed = code.contains("render: allowed");
            continue;
        }
        let code = code.split(" //").next().unwrap_or(code);
        if !allowed {
            for call in BLOCKING {
                if code.contains(call) {
                    found.push((i + 1, call));
                }
            }
        }
        allowed = false;
    }
    found
}

#[test]
fn views_do_not_block_while_they_draw() {
    let root = root();
    let mut files = Vec::new();
    for dir in ["app/src", "crates/components/src"] {
        sources(&root.join(dir), &mut files);
    }
    assert!(files.len() > 50, "found only {} files", files.len());
    let mut problems = Vec::new();
    for file in &files {
        // Starts the app before the first render.
        if file.ends_with("app/src/main.rs") {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for (line, call) in blocking_calls(&text) {
            problems.push(format!(
                "{}:{line}: {call}",
                file.strip_prefix(&root).unwrap_or(file).display()
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "views must not block while they draw; move this work to the host, a \
         platform answer or an async task:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_check_finds_blocking_calls() {
    let source = "fn view() {\n    let text = std::fs::read_to_string(\"a\");\n    // render: allowed\n    std::thread::sleep(d);\n    futures::executor::block_on(f); // a comment\n    // std::fs::write(\"x\")\n}\n#[cfg(test)]\nmod tests { fn t() { block_on(f); } }\n";
    assert_eq!(
        blocking_calls(source),
        vec![(2, "std::fs::"), (2, "fs::read"), (5, "block_on(")]
    );
}
