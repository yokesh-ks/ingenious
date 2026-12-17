//! A Pomodoro timer for Focus Mode (PRD 2.0 §6.2, Issue #437): work and
//! break blocks of the lengths set in Settings → Appearance, the time left
//! in the top bar, and a notification when a block ends.

use std::time::Duration;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use transport::{Connector, DefaultConnector};

use crate::capabilities::use_platform;
use crate::i18n::{now_millis, t, tf};

/// Where the lengths are kept, in minutes.
pub const WORK_KEY: &str = "pomodoro.work";
pub const BREAK_KEY: &str = "pomodoro.break";
pub const DEFAULT_WORK: u32 = 25;
pub const DEFAULT_BREAK: u32 = 5;
/// The longest block, in minutes.
pub const MAX_MINUTES: u32 = 180;

/// A stored length, or `default` when it is missing or out of range.
pub fn minutes(stored: Option<&str>, default: u32) -> u32 {
    stored
        .and_then(|text| text.trim().parse().ok())
        .filter(|m| (1..=MAX_MINUTES).contains(m))
        .unwrap_or(default)
}

/// The block lengths, in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lengths {
    pub work: u32,
    pub rest: u32,
}

impl Lengths {
    fn of(self, phase: Phase) -> i64 {
        i64::from(match phase {
            Phase::Work => self.work,
            Phase::Break => self.rest,
        }) * 60_000
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Work,
    Break,
}

impl Phase {
    fn next(self) -> Phase {
        match self {
            Phase::Work => Phase::Break,
            Phase::Break => Phase::Work,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Not started: a full work block is waiting.
    Idle,
    Running {
        ends_at: i64,
    },
    Paused {
        left: i64,
    },
}

/// The timer, driven by the times it is given so tests need no clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    pub phase: Phase,
    pub clock: Clock,
}

impl Default for Timer {
    fn default() -> Self {
        Timer {
            phase: Phase::Work,
            clock: Clock::Idle,
        }
    }
}

impl Timer {
    pub fn running(self) -> bool {
        matches!(self.clock, Clock::Running { .. })
    }

    /// Milliseconds left in the block at `now`.
    pub fn left(self, now: i64, lengths: Lengths) -> i64 {
        match self.clock {
            Clock::Idle => lengths.of(self.phase),
            Clock::Running { ends_at } => (ends_at - now).max(0),
            Clock::Paused { left } => left,
        }
    }

    /// Start, or carry on after a pause.
    pub fn start(&mut self, now: i64, lengths: Lengths) {
        let left = self.left(now, lengths);
        self.clock = Clock::Running {
            ends_at: now + left,
        };
    }

    pub fn pause(&mut self, now: i64, lengths: Lengths) {
        if self.running() {
            self.clock = Clock::Paused {
                left: self.left(now, lengths),
            };
        }
    }

    pub fn reset(&mut self) {
        *self = Timer::default();
    }

    /// Moves on to the next block when the running one has ended at
    /// `now`, returning the block that starts.
    pub fn tick(&mut self, now: i64, lengths: Lengths) -> Option<Phase> {
        let Clock::Running { ends_at } = self.clock else {
            return None;
        };
        if now < ends_at {
            return None;
        }
        self.phase = self.phase.next();
        self.clock = Clock::Running {
            ends_at: ends_at + lengths.of(self.phase),
        };
        Some(self.phase)
    }
}

/// `m:ss`, or `h:mm:ss` from an hour.
pub fn shown(left: i64) -> String {
    let seconds = (left + 999) / 1000;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The lengths kept in this app's preferences.
pub fn lengths(platform: &platform::Platform) -> Lengths {
    Lengths {
        work: minutes(platform.preferences.get(WORK_KEY).as_deref(), DEFAULT_WORK),
        rest: minutes(
            platform.preferences.get(BREAK_KEY).as_deref(),
            DEFAULT_BREAK,
        ),
    }
}

/// The timer in the top bar while Focus Mode is on.
#[component]
pub fn PomodoroTimer() -> Element {
    let platform = use_platform();
    // Read on every draw, and the timer draws every second, so a length
    // changed in Settings applies at once.
    let lengths = lengths(&platform);
    let mut timer = use_signal(Timer::default);
    let mut now = use_signal(now_millis);
    use_future(move || {
        let platform = platform.clone();
        async move {
            let clock = DefaultConnector::default();
            loop {
                clock.sleep(Duration::from_secs(1)).await;
                let at = now_millis();
                now.set(at);
                let lengths = self::lengths(&platform);
                if let Some(phase) = timer.write().tick(at, lengths) {
                    let (title, body) = ended(phase, lengths);
                    let _ = platform.notifications.notify(&title, &body).await;
                }
            }
        }
    });
    let current = timer();
    let left = shown(current.left(now(), lengths));
    rsx! {
        TimerView {
            phase: current.phase,
            running: current.running(),
            left,
            onstart: move |_| timer.write().start(now_millis(), lengths),
            onpause: move |_| timer.write().pause(now_millis(), lengths),
            onreset: move |_| timer.write().reset(),
        }
    }
}

/// What the notification says when a block ends and `phase` starts.
pub fn ended(phase: Phase, lengths: Lengths) -> (String, String) {
    match phase {
        Phase::Break => (
            t("focus.pomodoro.workDone"),
            tf(
                "focus.pomodoro.takeABreak",
                &[("minutes", &lengths.rest.to_string())],
            ),
        ),
        Phase::Work => (
            t("focus.pomodoro.breakDone"),
            tf(
                "focus.pomodoro.backToWork",
                &[("minutes", &lengths.work.to_string())],
            ),
        ),
    }
}

#[component]
pub fn TimerView(
    phase: Phase,
    running: bool,
    left: String,
    onstart: EventHandler<()>,
    onpause: EventHandler<()>,
    onreset: EventHandler<()>,
) -> Element {
    let label = t(match phase {
        Phase::Work => "focus.pomodoro.work",
        Phase::Break => "focus.pomodoro.break",
    });
    let (toggle, icon) = if running {
        (t("focus.pomodoro.pause"), IconType::Pause)
    } else {
        (t("focus.pomodoro.start"), IconType::Play)
    };
    rsx! {
        div {
            role: "timer",
            aria_label: t("focus.pomodoro.timer"),
            class: if phase == Phase::Break { "flex items-center gap-1 rounded-md bg-accent px-1.5 text-sm" } else { "flex items-center gap-1 rounded-md px-1.5 text-sm" },
            span { class: "text-xs text-muted-foreground", "{label}" }
            span { class: "font-mono tabular-nums", "{left}" }
            button {
                r#type: "button",
                title: toggle.clone(),
                aria_label: toggle,
                class: "rounded-md p-1 hover:bg-muted",
                onclick: move |_| if running { onpause.call(()) } else { onstart.call(()) },
                Icon { icon, class: "size-3.5" }
            }
            button {
                r#type: "button",
                title: t("focus.pomodoro.reset"),
                aria_label: t("focus.pomodoro.reset"),
                class: "rounded-md p-1 hover:bg-muted",
                onclick: move |_| onreset.call(()),
                Icon { icon: IconType::RotateCcw, class: "size-3.5" }
            }
        }
    }
}

/// Settings → Appearance: the lengths of the blocks.
#[component]
pub fn PomodoroSettings() -> Element {
    let platform = use_platform();
    let lengths = lengths(&platform);
    let fields = [
        (WORK_KEY, "focus.pomodoro.workMinutes", lengths.work),
        (BREAK_KEY, "focus.pomodoro.breakMinutes", lengths.rest),
    ];
    rsx! {
        fieldset { class: "flex flex-col gap-3 rounded-lg border p-3",
            legend { class: "px-1 text-sm font-medium", {t("focus.pomodoro.title")} }
            p { class: "text-sm text-muted-foreground", {t("focus.pomodoro.about")} }
            div { class: "flex flex-wrap gap-4",
                for (key, label, value) in fields {
                    label { key: "{key}", class: "flex flex-col gap-1 text-sm",
                        {t(label)}
                        input {
                            r#type: "number",
                            min: "1",
                            max: "{MAX_MINUTES}",
                            class: "h-8 w-24 rounded-md border bg-transparent px-2 text-sm",
                            value: "{value}",
                            onchange: {
                                let platform = platform.clone();
                                move |e: FormEvent| {
                                    let chosen = minutes(Some(&e.value()), value);
                                    let _ = platform.preferences.set(key, &chosen.to_string());
                                }
                            },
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

    const L: Lengths = Lengths { work: 25, rest: 5 };
    const MIN: i64 = 60_000;

    #[test]
    fn stored_lengths_are_read_and_bad_ones_fall_back() {
        assert_eq!(minutes(Some("50"), 25), 50);
        assert_eq!(minutes(Some("0"), 25), 25);
        assert_eq!(minutes(Some("999"), 25), 25);
        assert_eq!(minutes(Some("soon"), 5), 5);
        assert_eq!(minutes(None, 5), 5);
    }

    #[test]
    fn a_block_counts_down_pauses_and_carries_on() {
        let mut timer = Timer::default();
        assert_eq!(timer.left(0, L), 25 * MIN);
        timer.start(1_000, L);
        assert_eq!(timer.left(1_000 + 10 * MIN, L), 15 * MIN);
        timer.pause(1_000 + 10 * MIN, L);
        assert_eq!(timer.left(1_000 + 60 * MIN, L), 15 * MIN);
        timer.start(100 * MIN, L);
        assert_eq!(timer.left(100 * MIN, L), 15 * MIN);
        assert_eq!(timer.tick(114 * MIN, L), None);
    }

    #[test]
    fn the_end_of_a_block_starts_the_next_and_says_which() {
        let mut timer = Timer::default();
        timer.start(0, L);
        assert_eq!(timer.tick(25 * MIN, L), Some(Phase::Break));
        assert_eq!(timer.left(25 * MIN, L), 5 * MIN);
        assert_eq!(timer.tick(30 * MIN + 500, L), Some(Phase::Work));
        assert_eq!(timer.left(30 * MIN + 500, L), 25 * MIN - 500);
        timer.reset();
        assert_eq!(timer, Timer::default());
    }

    #[test]
    fn time_left_reads_as_minutes_and_seconds() {
        assert_eq!(shown(25 * MIN), "25:00");
        assert_eq!(shown(61_001), "1:02");
        assert_eq!(shown(0), "0:00");
        assert_eq!(shown(90 * MIN), "1:30:00");
    }

    #[test]
    fn the_notification_names_the_next_block() {
        let (title, body) = ended(Phase::Break, L);
        assert_eq!(title, "Work block done");
        assert!(body.contains('5'), "{body}");
        let (title, _) = ended(Phase::Work, L);
        assert_eq!(title, "Break over");
    }

    #[test]
    fn the_timer_shows_the_block_and_time_left() {
        fn view() -> Element {
            rsx! {
                TimerView {
                    phase: Phase::Work,
                    running: false,
                    left: "25:00",
                    onstart: |_| {},
                    onpause: |_| {},
                    onreset: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"timer\""), "{html}");
        assert!(html.contains("25:00") && html.contains("Start"), "{html}");
    }
}
