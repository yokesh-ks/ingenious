//! How long the work behind the heaviest views takes (Issue #633): a
//! transcript of 10,000 items, a large file tree and a terminal flood.
//! Run with `cargo bench -p ingenious-ui --bench render`; each line gives
//! the median of several runs. No outside harness: the numbers are for
//! comparing one change with the last, and the checks that fail on a
//! regression are the tests (only a window of rows renders, a flood
//! redraws once per batch, views never block).

use std::collections::{HashMap, HashSet};
use std::hint::black_box;
use std::time::{Duration, Instant};

use ingenious_ui::session::state::SessionState;
use ingenious_ui::terminal::{BATCH, SCROLLBACK, rows};
use ingenious_ui::views::virtual_list::{offsets, window};
use ingenious_ui::workspace::tree::{Listing, visible_rows};
use protocol::types::{DirectoryEntry, DirectoryListing, EntryKind, SessionEnvelope};

const RUNS: usize = 9;

fn median(mut work: impl FnMut()) -> Duration {
    work();
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[RUNS / 2]
}

fn report(name: &str, time: Duration) {
    println!("{name:<44} {:>10.3} ms", time.as_secs_f64() * 1000.0);
}

/// A transcript of `turns` turns: a question, a tool call and an answer.
fn transcript(turns: u64) -> Vec<SessionEnvelope> {
    let mut seq = 0;
    let mut out = Vec::new();
    let mut push = |event: serde_json::Value| {
        seq += 1;
        let mut value = event;
        value["seq"] = seq.into();
        value["ts"] = (1_700_000_000_000u64 + seq).into();
        value["session_id"] = "s1".into();
        out.push(serde_json::from_value(value).expect("envelope"));
    };
    for turn in 1..=turns {
        push(serde_json::json!({"type": "user_message", "text": format!("ask {turn}")}));
        push(serde_json::json!({"type": "turn_started", "turn": turn}));
        push(
            serde_json::json!({"type": "tool_call", "call_id": format!("c{turn}"), "name": "read", "args": {"path": "src/lib.rs"}}),
        );
        push(
            serde_json::json!({"type": "tool_result", "call_id": format!("c{turn}"), "output": "fn main() {}\n", "is_error": false}),
        );
        push(
            serde_json::json!({"type": "output", "chunk": "Some **markdown** answer.\n\n- one\n- two"}),
        );
        push(
            serde_json::json!({"type": "turn_ended", "turn": turn, "reason": {"kind": "completed"}}),
        );
    }
    out
}

fn folder(names: impl Iterator<Item = (String, bool)>) -> Listing {
    Listing::Ready(DirectoryListing {
        entries: names
            .map(|(name, dir)| DirectoryEntry {
                name,
                kind: if dir {
                    EntryKind::Directory
                } else {
                    EntryKind::File
                },
            })
            .collect(),
        truncated: false,
    })
}

fn main() {
    let events = transcript(3_334);
    let folded = SessionState::from_events(events.iter());
    assert!(folded.items.len() >= 10_000, "{} items", folded.items.len());
    report(
        "transcript: fold 10,000 items",
        median(|| {
            black_box(SessionState::from_events(events.iter()));
        }),
    );
    let heights: Vec<f64> = (0..10_000).map(|i| 80.0 + (i % 7) as f64 * 12.0).collect();
    report(
        "transcript: window over 10,000 rows",
        median(|| {
            let offsets = offsets(heights.iter().copied());
            black_box(window(&offsets, 400_000.0, 900.0, 900.0));
        }),
    );

    let mut listings = HashMap::new();
    let mut open = HashSet::new();
    listings.insert(
        String::new(),
        folder((0..200).map(|i| (format!("dir{i}"), true))),
    );
    for i in 0..200 {
        let path = format!("dir{i}");
        listings.insert(
            path.clone(),
            folder((0..100).map(|j| (format!("file{j}.rs"), false))),
        );
        open.insert(path);
    }
    report(
        "file tree: lay out 20,200 open rows",
        median(|| {
            black_box(visible_rows(&listings, &open));
        }),
    );

    let output: Vec<String> = (0..10_000)
        .map(|i| format!("\x1b[32mline\x1b[0m {i} {}\r\n", "x".repeat(60)))
        .collect();
    report(
        "terminal: parse 10,000 lines and draw",
        median(|| {
            let mut parser = vt100::Parser::new(
                std::num::NonZeroU16::new(40).unwrap(),
                std::num::NonZeroU16::new(120).unwrap(),
                SCROLLBACK,
            );
            for batch in output.chunks(BATCH) {
                for line in batch {
                    parser.process(line.as_bytes());
                }
                black_box(rows(parser.screen()));
            }
        }),
    );
}
