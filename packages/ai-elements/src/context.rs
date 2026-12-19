// SPDX-License-Identifier: Apache-2.0
//! Context (Issue #445): how much of the model's context the conversation
//! fills, as a small ring with the figures on hover. Modelled on
//! ai-elements' Context.

use dioxus::prelude::*;

use crate::i18n::{number, tf};

/// The share of the window used, from 0 to 100, when the window is known.
pub fn percent(tokens: u64, window: Option<u64>) -> Option<u8> {
    let window = window.filter(|w| *w > 0)?;
    Some(
        ((tokens as f64 / window as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8,
    )
}

/// A token count, short: 950, 12.3k, 1.2M.
pub fn short_tokens(tokens: u64) -> String {
    match tokens {
        0..1_000 => tokens.to_string(),
        1_000..1_000_000 => format!("{}k", number(tokens as f64 / 1_000.0, 1)),
        _ => format!("{}M", number(tokens as f64 / 1_000_000.0, 1)),
    }
}

/// The ring and the percentage. Nothing until a request has reported
/// its size.
#[component]
pub fn ContextUsage(tokens: u64, window: Option<u64>) -> Element {
    if tokens == 0 {
        return rsx! {};
    }
    let share = percent(tokens, window);
    let title = match window {
        Some(window) => tf(
            "aiElements.context.used",
            &[
                ("used", &short_tokens(tokens)),
                ("window", &short_tokens(window)),
            ],
        ),
        None => tf(
            "aiElements.context.usedNoWindow",
            &[("used", &short_tokens(tokens))],
        ),
    };
    // A circle of radius 7 has a circumference of about 44.
    let dash = share.map(|p| 44.0 * f64::from(p) / 100.0).unwrap_or(0.0);
    let tone = match share {
        Some(p) if p >= 90 => "text-destructive",
        Some(p) if p >= 70 => "text-amber-500",
        _ => "text-muted-foreground",
    };
    rsx! {
        span {
            "data-slot": "context",
            role: "meter",
            aria_label: "{title}",
            aria_valuenow: share.map(|p| p.to_string()),
            aria_valuemin: "0",
            aria_valuemax: "100",
            title: "{title}",
            class: "inline-flex items-center gap-1 px-1 text-xs {tone}",
            svg { view_box: "0 0 18 18", class: "size-4 -rotate-90",
                circle { cx: "9", cy: "9", r: "7", fill: "none", stroke: "currentColor", stroke_opacity: "0.25", stroke_width: "2" }
                circle {
                    cx: "9", cy: "9", r: "7", fill: "none", stroke: "currentColor", stroke_width: "2",
                    stroke_dasharray: "{dash} 44",
                }
            }
            match share {
                Some(p) => rsx! { span { "{p}%" } },
                None => rsx! { span { {short_tokens(tokens)} } },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_is_rounded_and_capped_and_unknown_without_a_window() {
        assert_eq!(percent(50_000, Some(200_000)), Some(25));
        assert_eq!(percent(300_000, Some(200_000)), Some(100));
        assert_eq!(percent(10, None), None);
        assert_eq!(percent(10, Some(0)), None);
        assert_eq!(short_tokens(950), "950");
        assert!(short_tokens(12_300).ends_with('k'));
        assert!(short_tokens(1_200_000).ends_with('M'));
    }
}
