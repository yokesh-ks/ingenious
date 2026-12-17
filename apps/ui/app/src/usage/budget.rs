//! Agent spend against the caps set in Settings → Usage (#559).

use dioxus::prelude::*;
use protocol::types::{BudgetAction, BudgetLevel, BudgetLine, BudgetPeriod, BudgetStatus};

use super::{NOTE, SMALL, Tone, tone_bar, tone_text};
use crate::app::Route;
use crate::i18n::{money, percent, relative, t, tf};
use crate::settings::OUTLINE;

// i18n: not translatable (a settings page's address).
const SETTINGS: &str = "usage";
// i18n: not translatable (a currency code).
const USD: &str = "USD";

fn level_tone(level: BudgetLevel) -> Tone {
    match level {
        BudgetLevel::Under => Tone::Fine,
        BudgetLevel::Near => Tone::Watch,
        BudgetLevel::Reached => Tone::Near,
    }
}

fn period_name(period: BudgetPeriod) -> String {
    t(match period {
        BudgetPeriod::Day => "usage.budget.day",
        BudgetPeriod::Week => "usage.budget.week",
        BudgetPeriod::Month => "usage.budget.month",
    })
}

/// How full a cap is, from 0 to 1; a cap of zero is full.
pub fn share(line: &BudgetLine) -> f64 {
    if line.cap <= 0.0 {
        1.0
    } else {
        (line.spent / line.cap).max(0.0)
    }
}

#[component]
pub fn BudgetSection(status: BudgetStatus) -> Element {
    let held = status
        .lines
        .iter()
        .find(|line| Some(line.period) == status.reached)
        .cloned();
    let key = match status.caps.at_cap {
        BudgetAction::Pause => "usage.budget.paused",
        BudgetAction::FreeModelsOnly => "usage.budget.freeOnly",
    };
    let notice = held.map(|line| tf(key, &[("when", &relative(line.until))]));
    rsx! {
        section { "aria-label": t("usage.budget.title"), class: "flex flex-col gap-2 rounded-lg border p-3",
            div { class: "flex items-center justify-between gap-2",
                h3 { class: "font-medium", {t("usage.budget.title")} }
                Link {
                    class: OUTLINE,
                    to: Route::Settings { section: SETTINGS.into() },
                    {t("usage.budget.change")}
                }
            }
            if let Some(notice) = notice {
                p { role: "alert", class: "text-sm text-destructive", {notice} }
            }
            ul { class: "flex flex-col gap-3",
                for line in status.lines.iter() {
                    CapRow { key: "{line.from}-{line.until}", line: line.clone() }
                }
            }
            p { class: SMALL, {t("usage.budget.estimate")} }
        }
    }
}

#[component]
fn CapRow(line: BudgetLine) -> Element {
    let tone = level_tone(line.level);
    let full = share(&line);
    let width = (full * 100.0).clamp(0.0, 100.0);
    let name = period_name(line.period);
    rsx! {
        li { class: "flex flex-col gap-1",
            div { class: "flex items-center justify-between gap-2 text-sm",
                span { {name.clone()} }
                span { class: "tabular-nums {tone_text(tone)}",
                    {tf("usage.budget.spentOf", &[("spent", &money(line.spent, USD)), ("cap", &money(line.cap, USD))])}
                }
            }
            div {
                role: "progressbar",
                "aria-label": name,
                aria_valuemin: "0",
                aria_valuemax: "100",
                aria_valuenow: "{width}",
                class: "h-2 w-full overflow-hidden rounded-full bg-secondary",
                div { class: tone_bar(tone), style: "width: {width}%" }
            }
            p { class: NOTE,
                {tf("usage.budget.resets", &[("share", &percent(full)), ("when", &relative(line.until))])}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(cap: f64, spent: f64) -> BudgetLine {
        BudgetLine {
            period: BudgetPeriod::Day,
            cap,
            spent,
            from: 0,
            until: 1,
            level: BudgetLevel::Under,
        }
    }

    #[test]
    fn a_cap_s_share_is_spend_over_cap_and_a_zero_cap_is_full() {
        assert_eq!(share(&line(10.0, 2.5)), 0.25);
        assert_eq!(share(&line(0.0, 0.0)), 1.0);
        assert_eq!(level_tone(BudgetLevel::Reached), Tone::Near);
    }
}
