//! The widget an answer shows above its text (PRD 2.0 §7, #469): a
//! calculation, the weather or a stock price, read from the `widget`
//! tool's typed result.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::Widget;
use serde_json::Value;

use super::cards::CARD;
use crate::i18n::{number, percent, t, tf};

/// The widget in a tool result's meta, when it holds one.
pub fn widget_of(meta: Option<&Value>) -> Option<Widget> {
    serde_json::from_value(meta?.get("widget")?.clone()).ok()
}

/// Words for a weather condition the host names.
fn condition(name: &str) -> String {
    t(match name {
        "clear" => "widget.weather.clear",
        "cloudy" => "widget.weather.cloudy",
        "fog" => "widget.weather.fog",
        "drizzle" => "widget.weather.drizzle",
        "rain" => "widget.weather.rain",
        "snow" => "widget.weather.snow",
        "showers" => "widget.weather.showers",
        "thunderstorm" => "widget.weather.thunderstorm",
        _ => "widget.weather.unknown",
    })
}

/// A number in the chosen language: whole when it is whole, else with two
/// decimals.
fn short(value: f64) -> String {
    let fraction = if value.fract() == 0.0 { 0 } else { 2 };
    number(value, fraction)
}

/// A change in percent, signed.
fn change(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{}", percent(value / 100.0))
}

#[component]
pub fn WidgetCard(widget: Widget) -> Element {
    let body = match widget {
        Widget::Calculator { expression, result } => rsx! {
            div { class: "flex items-center gap-2 text-muted-foreground",
                Icon { icon: IconType::Calculator, class: "size-4" }
                span { class: "text-xs", {t("widget.calculator.title")} }
            }
            p { class: "font-mono text-sm text-muted-foreground", "{expression}" }
            p { class: "font-mono text-2xl font-semibold", "= {result}" }
        },
        Widget::Weather {
            location,
            temperature_c,
            condition: name,
        } => rsx! {
            div { class: "flex items-center gap-2 text-muted-foreground",
                Icon { icon: IconType::Cloud, class: "size-4" }
                span { class: "text-xs", "{location}" }
            }
            p { class: "text-2xl font-semibold",
                {tf("widget.weather.temperature", &[("degrees", &short(temperature_c))])}
            }
            p { class: "text-sm text-muted-foreground", {condition(&name)} }
        },
        Widget::Stock {
            symbol,
            price,
            change_percent,
        } => {
            let up = change_percent.is_some_and(|c| c >= 0.0);
            rsx! {
                div { class: "flex items-center gap-2 text-muted-foreground",
                    Icon { icon: IconType::TrendingUp, class: "size-4" }
                    span { class: "text-xs font-medium", "{symbol}" }
                }
                p { class: "text-2xl font-semibold", {short(price)} }
                if let Some(c) = change_percent {
                    p {
                        class: if up { "text-sm text-green-600" } else { "text-sm text-destructive" },
                        {change(c)}
                    }
                }
            }
        }
        Widget::Unavailable { widget } => {
            let what = t(if widget == "stock" {
                "widget.unavailable.stock"
            } else {
                "widget.unavailable.weather"
            });
            rsx! {
                p { class: "text-sm", "{what}" }
                p { class: "text-xs text-muted-foreground", {t("widget.unavailable.hint")} }
            }
        }
    };
    rsx! {
        div { class: "{CARD} flex flex-col gap-1 p-3", "data-widget": "true", {body} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_widget_is_read_from_the_tool_meta() {
        let meta =
            json!({"widget": {"kind": "calculator", "expression": "12 * 7", "result": "84"}});
        assert_eq!(
            widget_of(Some(&meta)),
            Some(Widget::Calculator {
                expression: "12 * 7".into(),
                result: "84".into()
            })
        );
        assert_eq!(widget_of(Some(&json!({"screenshot": {}}))), None);
        assert_eq!(widget_of(None), None);
    }

    #[test]
    fn numbers_are_formatted_for_the_language_and_changes_carry_a_sign() {
        assert_eq!(short(21.0), "21");
        assert_eq!(short(187.456), "187.46");
        assert_eq!(short(1234.5), "1,234.5");
        assert_eq!(change(1.5), "+1.5%");
        assert!(change(-0.25).starts_with('-'), "{}", change(-0.25));
    }

    #[test]
    fn each_card_renders() {
        for widget in [
            Widget::Calculator {
                expression: "2 + 2".into(),
                result: "4".into(),
            },
            Widget::Weather {
                location: "Chennai".into(),
                temperature_c: 31.0,
                condition: "rain".into(),
            },
            Widget::Stock {
                symbol: "ACME".into(),
                price: 12.5,
                change_percent: Some(-1.0),
            },
            Widget::Unavailable {
                widget: "stock".into(),
            },
        ] {
            let mut dom = VirtualDom::new_with_props(WidgetCard, WidgetCardProps { widget });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains("data-widget"), "{html}");
        }
    }
}
