// SPDX-License-Identifier: Apache-2.0
//! DotMatrix: a 5×5 dot indicator with one blink pattern per agent state
//! (PRD Part I §19.2). It inherits `currentColor`; outcome states take their
//! colour from `--dot-matrix-<tone>`, which falls back to the theme tokens.
//!
//! The frames play as SVG animation, so they cost the UI thread nothing.
//! With reduced motion on, a still first frame shows instead.

use dioxus::prelude::*;
use tw_merge::tw_merge;

use crate::i18n::t;

/// The states the indicator shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DotMatrixState {
    Idle,
    Loading,
    Thinking,
    Streaming,
    Searching,
    Syncing,
    Connecting,
    Waiting,
    Uploading,
    Downloading,
    Listening,
    Speaking,
    Recording,
    Success,
    Error,
    Warning,
    Info,
    Paused,
    Stopped,
    Offline,
}

impl DotMatrixState {
    /// Every state, in the order the PRD lists them.
    pub const ALL: [Self; 20] = [
        Self::Idle,
        Self::Loading,
        Self::Thinking,
        Self::Streaming,
        Self::Searching,
        Self::Syncing,
        Self::Connecting,
        Self::Waiting,
        Self::Uploading,
        Self::Downloading,
        Self::Listening,
        Self::Speaking,
        Self::Recording,
        Self::Success,
        Self::Error,
        Self::Warning,
        Self::Info,
        Self::Paused,
        Self::Stopped,
        Self::Offline,
    ];

    /// The state's name, as `data-state` shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Loading => "loading",
            Self::Thinking => "thinking",
            Self::Streaming => "streaming",
            Self::Searching => "searching",
            Self::Syncing => "syncing",
            Self::Connecting => "connecting",
            Self::Waiting => "waiting",
            Self::Uploading => "uploading",
            Self::Downloading => "downloading",
            Self::Listening => "listening",
            Self::Speaking => "speaking",
            Self::Recording => "recording",
            Self::Success => "success",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
            Self::Offline => "offline",
        }
    }

    /// The catalogue key that names the state for screen readers.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Idle => "aiElements.dotMatrix.idle",
            Self::Loading => "aiElements.dotMatrix.loading",
            Self::Thinking => "aiElements.dotMatrix.thinking",
            Self::Streaming => "aiElements.dotMatrix.streaming",
            Self::Searching => "aiElements.dotMatrix.searching",
            Self::Syncing => "aiElements.dotMatrix.syncing",
            Self::Connecting => "aiElements.dotMatrix.connecting",
            Self::Waiting => "aiElements.dotMatrix.waiting",
            Self::Uploading => "aiElements.dotMatrix.uploading",
            Self::Downloading => "aiElements.dotMatrix.downloading",
            Self::Listening => "aiElements.dotMatrix.listening",
            Self::Speaking => "aiElements.dotMatrix.speaking",
            Self::Recording => "aiElements.dotMatrix.recording",
            Self::Success => "aiElements.dotMatrix.success",
            Self::Error => "aiElements.dotMatrix.error",
            Self::Warning => "aiElements.dotMatrix.warning",
            Self::Info => "aiElements.dotMatrix.info",
            Self::Paused => "aiElements.dotMatrix.paused",
            Self::Stopped => "aiElements.dotMatrix.stopped",
            Self::Offline => "aiElements.dotMatrix.offline",
        }
    }
}

/// A frame: 5 rows of 5 cells, `#` lit and `.` dark.
pub type Frame = [[bool; SIZE]; SIZE];

const SIZE: usize = 5;
const BLANK: Frame = [[false; SIZE]; SIZE];

/// A state's frames, how long each shows, and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub frames: Vec<Frame>,
    /// Milliseconds each frame shows; 0 for a still state.
    pub interval: u32,
    pub tone: Option<Tone>,
}

/// The colour an outcome state takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Error,
    Warning,
    Info,
}

impl Tone {
    fn color(self) -> &'static str {
        match self {
            Self::Success => "var(--dot-matrix-success, var(--proof))",
            Self::Error => "var(--dot-matrix-error, var(--halt))",
            Self::Warning => "var(--dot-matrix-warning, var(--gate-ink))",
            Self::Info => "var(--dot-matrix-info, var(--up))",
        }
    }
}

fn cells(lit: &[(usize, usize)]) -> Frame {
    let mut frame = BLANK;
    for &(r, c) in lit {
        if r < SIZE && c < SIZE {
            frame[r][c] = true;
        }
    }
    frame
}

fn drawn(rows: [&str; SIZE]) -> Frame {
    let mut frame = BLANK;
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.chars().enumerate().take(SIZE) {
            frame[r][c] = cell == '#';
        }
    }
    frame
}

/// The 16 cells of the outer ring, clockwise from the top-left corner.
fn ring() -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = (0..5).map(|c| (0, c)).collect();
    out.extend((1..5).map(|r| (r, 4)));
    out.extend([3, 2, 1, 0].map(|c| (4, c)));
    out.extend([3, 2, 1].map(|r| (r, 0)));
    out
}

fn ring_run(offsets: &[usize]) -> Vec<Frame> {
    let ring = ring();
    (0..ring.len())
        .map(|i| {
            let lit: Vec<_> = offsets.iter().map(|o| ring[(i + o) % ring.len()]).collect();
            cells(&lit)
        })
        .collect()
}

fn pattern(frames: Vec<Frame>, interval: u32) -> Pattern {
    Pattern {
        frames,
        interval,
        tone: None,
    }
}

fn toned(frames: Vec<Frame>, interval: u32, tone: Tone) -> Pattern {
    Pattern {
        frames,
        interval,
        tone: Some(tone),
    }
}

/// The pattern a state shows.
pub fn pattern_of(state: DotMatrixState) -> Pattern {
    use DotMatrixState as S;
    match state {
        S::Idle => pattern(vec![cells(&[(2, 2)]), BLANK], 1200),
        S::Loading => pattern(ring_run(&[0, 1, 2]), 70),
        S::Thinking => pattern(
            vec![cells(&[(2, 0)]), cells(&[(2, 2)]), cells(&[(2, 4)]), BLANK],
            280,
        ),
        S::Streaming => pattern(
            (0..5).map(|c| cells(&[(1, c), (2, c), (3, c)])).collect(),
            120,
        ),
        S::Searching => pattern(
            [0, 1, 2, 3, 4, 3, 2, 1]
                .iter()
                .map(|&c| cells(&(0..5).map(|r| (r, c)).collect::<Vec<_>>()))
                .collect(),
            110,
        ),
        S::Syncing => pattern(ring_run(&[0, 8]), 90),
        S::Connecting => pattern(
            vec![
                cells(&[(2, 2)]),
                cells(&[(1, 2), (2, 1), (2, 3), (3, 2)]),
                cells(&ring()),
                BLANK,
            ],
            260,
        ),
        S::Waiting => pattern(
            vec![
                drawn(["#####", ".###.", "..#..", ".....", "....."]),
                drawn([".....", ".....", "..#..", ".###.", "#####"]),
            ],
            700,
        ),
        S::Uploading => pattern(
            [4, 3, 2, 1, 0]
                .iter()
                .map(|&r| cells(&[(r, 2), (r + 1, 1), (r + 1, 3)]))
                .collect(),
            140,
        ),
        S::Downloading => pattern(
            (0..5usize)
                .map(|r| {
                    let mut lit = vec![(r, 2)];
                    if let Some(above) = r.checked_sub(1) {
                        lit.extend([(above, 1), (above, 3)]);
                    }
                    cells(&lit)
                })
                .collect(),
            140,
        ),
        S::Listening => pattern(
            vec![
                drawn([".....", ".....", "..#..", "#.#.#", "#####"]),
                drawn([".....", "..#..", ".##.#", "###.#", "#####"]),
                drawn(["..#..", ".##..", "###.#", "#####", "#####"]),
                drawn([".....", ".#...", "##..#", "###.#", "#####"]),
            ],
            160,
        ),
        S::Speaking => pattern(
            vec![
                cells(&[(2, 2)]),
                cells(&[(1, 1), (1, 3), (3, 1), (3, 3), (2, 2)]),
                cells(&[
                    (0, 0),
                    (0, 4),
                    (4, 0),
                    (4, 4),
                    (1, 1),
                    (1, 3),
                    (3, 1),
                    (3, 3),
                ]),
            ],
            200,
        ),
        S::Recording => toned(
            vec![drawn([".....", ".###.", ".###.", ".###.", "....."]), BLANK],
            600,
            Tone::Error,
        ),
        S::Success => toned(
            vec![drawn(["....#", "...#.", "#.#..", ".#...", "....."])],
            0,
            Tone::Success,
        ),
        S::Error => toned(
            vec![drawn(["#...#", ".#.#.", "..#..", ".#.#.", "#...#"]), BLANK],
            500,
            Tone::Error,
        ),
        S::Warning => toned(
            vec![drawn(["..#..", "..#..", "..#..", ".....", "..#.."]), BLANK],
            650,
            Tone::Warning,
        ),
        S::Info => toned(
            vec![drawn(["..#..", ".....", "..#..", "..#..", "..#.."])],
            0,
            Tone::Info,
        ),
        S::Paused => pattern(
            vec![drawn([".#.#.", ".#.#.", ".#.#.", ".#.#.", ".#.#."])],
            0,
        ),
        S::Stopped => pattern(
            vec![drawn([".....", ".###.", ".###.", ".###.", "....."])],
            0,
        ),
        S::Offline => pattern(
            vec![drawn(["....#", "...#.", "..#..", ".#...", "#...."])],
            0,
        ),
    }
}

const LIT: &str = "1";
const DARK: &str = "0.15";

fn opacity(lit: bool) -> &'static str {
    if lit { LIT } else { DARK }
}

/// The `values` list of one cell's opacity animation across the frames.
fn cell_values(frames: &[Frame], r: usize, c: usize) -> String {
    frames
        .iter()
        .map(|frame| opacity(frame[r][c]))
        .collect::<Vec<_>>()
        .join(";")
}

/// The DotMatrix indicator. `label` names what it means for screen
/// readers; it defaults to the state's name in the reader's language.
#[component]
pub fn DotMatrix(
    state: DotMatrixState,
    #[props(into, default)] label: Option<String>,
    #[props(into, default)] class: String,
) -> Element {
    let pattern = pattern_of(state);
    let animated = pattern.interval > 0 && pattern.frames.len() > 1;
    let label = label.unwrap_or_else(|| t(state.label_key()));
    let style = pattern
        .tone
        .map(|tone| format!("color: {}", tone.color()))
        .unwrap_or_default();
    let duration = format!(
        "{}ms",
        u64::from(pattern.interval) * pattern.frames.len() as u64
    );
    let first = pattern.frames[0];
    let frames = pattern.frames.clone();
    rsx! {
        span {
            role: "status",
            aria_label: "{label}",
            "data-state": state.name(),
            class: tw_merge!("inline-flex size-4 shrink-0", class),
            style,
            if animated {
                svg {
                    view_box: "0 0 5 5",
                    "aria-hidden": "true",
                    "data-slot": "dot-matrix",
                    "data-motion": "animated",
                    class: "size-full motion-reduce:hidden",
                    for r in 0..SIZE {
                        for c in 0..SIZE {
                            circle {
                                key: "{r}-{c}",
                                cx: "{c as f32 + 0.5}",
                                cy: "{r as f32 + 0.5}",
                                r: "0.36",
                                fill: "currentColor",
                                opacity: opacity(first[r][c]),
                                animate {
                                    "attributeName": "opacity",
                                    "values": cell_values(&frames, r, c),
                                    "dur": "{duration}",
                                    "calcMode": "discrete",
                                    "repeatCount": "indefinite",
                                }
                            }
                        }
                    }
                }
            }
            svg {
                view_box: "0 0 5 5",
                "aria-hidden": "true",
                "data-slot": "dot-matrix",
                "data-motion": "still",
                class: if animated { "hidden size-full motion-reduce:block" } else { "size-full" },
                for r in 0..SIZE {
                    for c in 0..SIZE {
                        circle {
                            key: "{r}-{c}",
                            cx: "{c as f32 + 0.5}",
                            cy: "{r as f32 + 0.5}",
                            r: "0.36",
                            fill: "currentColor",
                            "data-lit": if first[r][c] { "" },
                            opacity: opacity(first[r][c]),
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
    fn every_state_has_frames_and_still_states_do_not_move() {
        for state in DotMatrixState::ALL {
            let pattern = pattern_of(state);
            assert!(!pattern.frames.is_empty(), "{state:?}");
            if pattern.interval == 0 {
                assert_eq!(pattern.frames.len(), 1, "{state:?}");
            }
        }
        assert_eq!(DotMatrixState::ALL.len(), 20);
    }

    #[test]
    fn the_patterns_match_the_react_ones() {
        assert_eq!(pattern_of(DotMatrixState::Loading).frames.len(), 16);
        assert_eq!(pattern_of(DotMatrixState::Searching).frames.len(), 8);
        let up = pattern_of(DotMatrixState::Uploading).frames;
        assert_eq!(up[0], cells(&[(4, 2)]));
        assert_eq!(up[4], cells(&[(0, 2), (1, 1), (1, 3)]));
        let down = pattern_of(DotMatrixState::Downloading).frames;
        assert_eq!(down[0], cells(&[(0, 2)]));
        assert_eq!(down[4], cells(&[(4, 2), (3, 1), (3, 3)]));
        assert_eq!(
            pattern_of(DotMatrixState::Recording).tone,
            Some(Tone::Error)
        );
    }

    #[test]
    fn a_cell_animates_through_every_frame() {
        let frames = pattern_of(DotMatrixState::Thinking).frames;
        assert_eq!(cell_values(&frames, 2, 0), "1;0.15;0.15;0.15");
        assert_eq!(cell_values(&frames, 2, 2), "0.15;1;0.15;0.15");
    }
}
