//! The Usage page's priority board (Issue #558): accounts ranked by their
//! most pressing meter, a warning when one is burning fast, and a check,
//! after asking, of a reset the provider announced.

use dioxus::prelude::*;
use protocol::types::{UsageAccount, UsageBoardRow, UsagePace};

use super::{NOTE, REFRESH, SMALL, account_title, meter_name, tone, tone_text};
use crate::host::use_host;
use crate::i18n::{number, percent, relative, t, tf};
use crate::messages::host_error;
use crate::settings::{OUTLINE, PRIMARY};
use crate::shell::encode;

const BURNING: &str = "inline-flex items-center rounded-md bg-destructive/10 px-1.5 py-0.5 text-[11px] font-medium text-destructive";

/// What the board says about a meter's pace.
pub fn pace_text(pace: &UsagePace) -> Option<String> {
    match (
        pace.burning,
        pace.runs_out_at,
        pace.resets_at,
        pace.per_hour,
    ) {
        (true, Some(out), Some(reset), _) => Some(tf(
            "usage.board.runsOut",
            &[("when", &relative(out)), ("reset", &relative(reset))],
        )),
        (_, _, _, Some(rate)) if rate > 0.0 => {
            Some(tf("usage.board.rising", &[("rate", &number(rate, 1))]))
        }
        _ => None,
    }
}

#[component]
pub fn Board(rows: Vec<UsageBoardRow>, on_checked: EventHandler<Vec<UsageAccount>>) -> Element {
    rsx! {
        section { "aria-label": t("usage.board.title"), class: "flex flex-col gap-2",
            div {
                h3 { class: "font-medium", {t("usage.board.title")} }
                p { class: NOTE, {t("usage.board.about")} }
            }
            ol { class: "flex flex-col gap-2",
                for row in rows.iter() {
                    BoardRow {
                        key: "{row.provider}/{row.account}",
                        row: row.clone(),
                        on_checked,
                    }
                }
            }
        }
    }
}

#[component]
fn BoardRow(row: UsageBoardRow, on_checked: EventHandler<Vec<UsageAccount>>) -> Element {
    let title = account_title(&row.provider_name, &row.account);
    rsx! {
        li { class: "flex flex-col gap-2 rounded-lg border p-3",
            p { class: "text-sm font-medium", {title} }
            for pace in row.meters.iter() {
                PaceRow {
                    key: "{pace.label}",
                    pace: pace.clone(),
                    provider: row.provider.clone(),
                    provider_name: row.provider_name.clone(),
                    on_checked,
                }
            }
        }
    }
}

#[component]
fn PaceRow(
    pace: UsagePace,
    provider: String,
    provider_name: String,
    on_checked: EventHandler<Vec<UsageAccount>>,
) -> Element {
    let host = use_host();
    let mut asking = use_signal(|| false);
    let mut checking = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let level = tone(pace.percent);
    let check = move |_| {
        let host = host.clone();
        let path = format!("{REFRESH}?provider={}", encode(&provider));
        checking.set(true);
        error.set(None);
        spawn(async move {
            match host.post_for::<Vec<UsageAccount>>(&path).await {
                Ok(found) => {
                    asking.set(false);
                    on_checked.call(found);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            checking.set(false);
        });
    };
    rsx! {
        div { class: "flex flex-col gap-1",
            div { class: "flex items-center justify-between gap-2 text-sm",
                span { class: "flex items-center gap-2",
                    {meter_name(&pace.label)}
                    if pace.burning {
                        span { class: BURNING, {t("usage.board.burning")} }
                    }
                }
                span { class: "tabular-nums {tone_text(level)}", {percent(pace.percent / 100.0)} }
            }
            if let Some(text) = pace_text(&pace) {
                p { class: if pace.burning { "text-xs text-destructive" } else { SMALL }, {text} }
            }
            if let Some(seen) = pace.reset_seen_at {
                p { class: SMALL, {tf("usage.board.resetSeen", &[("when", &relative(seen))])} }
            }
            if pace.reset_due {
                if asking() {
                    div { class: "flex flex-wrap items-center gap-2",
                        p { class: "text-xs",
                            {tf("usage.board.confirmCheck", &[("provider", &provider_name)])}
                        }
                        button {
                            r#type: "button",
                            class: PRIMARY,
                            disabled: checking(),
                            onclick: check,
                            {t("usage.board.askNow")}
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            disabled: checking(),
                            onclick: move |_| asking.set(false),
                            {t("common.cancel")}
                        }
                    }
                } else {
                    div { class: "flex flex-wrap items-center gap-2",
                        p { class: SMALL, {t("usage.board.resetDue")} }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            onclick: move |_| asking.set(true),
                            {t("usage.board.checkReset")}
                        }
                    }
                }
            } else if let Some(at) = pace.resets_at {
                p { class: SMALL, {tf("usage.meter.resets", &[("when", &relative(at))])} }
            }
            if let Some(error) = error() {
                p { role: "alert", class: "text-xs text-destructive", {error} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pace(burning: bool, per_hour: Option<f64>) -> UsagePace {
        UsagePace {
            label: "five_hour".into(),
            percent: 60.0,
            resets_at: Some(10),
            per_hour,
            runs_out_at: Some(5),
            burning,
            reset_due: false,
            reset_seen_at: None,
        }
    }

    #[test]
    fn a_burning_meter_says_when_it_runs_out_and_a_rising_one_its_rate() {
        let burning = pace_text(&pace(true, Some(20.0))).unwrap();
        let rising = pace_text(&pace(false, Some(20.0))).unwrap();
        assert_ne!(burning, rising);
        assert!(rising.contains("20"));
        assert_eq!(pace_text(&pace(false, Some(0.0))), None);
        assert_eq!(pace_text(&pace(false, None)), None);
    }
}
