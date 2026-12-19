//! Settings → Usage (PRD 2.0 §14, #559): daily, weekly and monthly spend
//! caps, the percent at which a warning appears, and what happens to
//! agents at a cap.

use dioxus::prelude::*;
use protocol::types::{BudgetAction, BudgetCaps, BudgetStatus};

use super::{Failure, INPUT, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/budget";

/// A typed amount: blank is no cap, anything else must be a number of
/// zero or more.
pub fn amount(text: &str) -> Result<Option<f64>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<f64>() {
        Ok(value) if value.is_finite() && value >= 0.0 => Ok(Some(value)),
        _ => Err(()),
    }
}

/// An amount as the field shows it.
fn shown(value: Option<f64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

#[component]
pub fn UsageSettingsSection() -> Element {
    let (saved, _) = use_load::<BudgetCaps>(PATH);
    rsx! {
        match &*saved.read() {
            Load::Reading => rsx! {
                p { class: "text-sm text-muted-foreground", {t("common.loading")} }
            },
            Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
            Load::Ready(caps) => rsx! { CapsForm { caps: caps.clone() } },
        }
    }
}

#[component]
fn CapField(id: &'static str, label: String, value: Signal<String>) -> Element {
    let mut value = value;
    rsx! {
        label { r#for: id, class: "flex flex-col gap-1 text-sm",
            span { class: "font-medium", "{label}" }
            input {
                id,
                class: "{INPUT} w-36",
                r#type: "number",
                min: "0",
                step: "0.01",
                inputmode: "decimal",
                placeholder: t("settings.usage.noCap"),
                value: "{value}",
                oninput: move |e| value.set(e.value()),
            }
        }
    }
}

#[component]
fn CapsForm(caps: BudgetCaps) -> Element {
    let host = use_host();
    let daily = use_signal(|| shown(caps.daily));
    let weekly = use_signal(|| shown(caps.weekly));
    let monthly = use_signal(|| shown(caps.monthly));
    let mut warn = use_signal(|| caps.warn_percent.to_string());
    let mut at_cap = use_signal(|| caps.at_cap);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<Result<(), String>>);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let (Ok(d), Ok(w), Ok(m)) = (amount(&daily()), amount(&weekly()), amount(&monthly()))
        else {
            note.set(Some(Err(t("settings.usage.badAmount"))));
            return;
        };
        let Some(warn_percent) = warn()
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|p| (1..=99).contains(p))
        else {
            note.set(Some(Err(t("settings.usage.badPercent"))));
            return;
        };
        let body = BudgetCaps {
            daily: d,
            weekly: w,
            monthly: m,
            warn_percent,
            at_cap: at_cap(),
        };
        let host = host.clone();
        let (mut daily, mut weekly, mut monthly) = (daily, weekly, monthly);
        busy.set(true);
        spawn(async move {
            match host.put::<_, BudgetStatus>(PATH, &body).await {
                Ok(status) => {
                    // Show the caps as the host keeps them, to the cent.
                    daily.set(shown(status.caps.daily));
                    weekly.set(shown(status.caps.weekly));
                    monthly.set(shown(status.caps.monthly));
                    note.set(Some(Ok(())));
                }
                Err(err) => note.set(Some(Err(host_error(&err)))),
            }
            busy.set(false);
        });
    };
    let pause = at_cap() == BudgetAction::Pause;
    rsx! {
        section { "aria-labelledby": "usage-caps", class: "flex flex-col gap-4",
            h3 { id: "usage-caps", class: "font-medium", {t("settings.usage.capsTitle")} }
            p { class: "text-sm text-muted-foreground", {t("settings.usage.capsAbout")} }
            form { class: "flex flex-col gap-4", onsubmit: save,
                div { class: "flex flex-wrap gap-4",
                    CapField { id: "cap-daily", label: t("settings.usage.daily"), value: daily }
                    CapField { id: "cap-weekly", label: t("settings.usage.weekly"), value: weekly }
                    CapField { id: "cap-monthly", label: t("settings.usage.monthly"), value: monthly }
                }
                label { r#for: "cap-warn", class: "flex flex-col gap-1 text-sm",
                    span { class: "font-medium", {t("settings.usage.warnAt")} }
                    span { class: "text-xs text-muted-foreground", {t("settings.usage.warnHint")} }
                    input {
                        id: "cap-warn",
                        class: "{INPUT} w-24",
                        r#type: "number",
                        min: "1",
                        max: "99",
                        value: "{warn}",
                        oninput: move |e| warn.set(e.value()),
                    }
                }
                fieldset { class: "flex flex-col gap-1 text-sm",
                    legend { class: "mb-1 font-medium", {t("settings.usage.atCap")} }
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "radio",
                            name: "usage-at-cap",
                            checked: pause,
                            onchange: move |_| at_cap.set(BudgetAction::Pause),
                        }
                        {t("settings.usage.pause")}
                    }
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "radio",
                            name: "usage-at-cap",
                            checked: !pause,
                            onchange: move |_| at_cap.set(BudgetAction::FreeModelsOnly),
                        }
                        {t("settings.usage.freeOnly")}
                    }
                }
                div {
                    button { class: PRIMARY, r#type: "submit", disabled: busy(), {t("settings.usage.save")} }
                }
            }
            match note() {
                Some(Ok(())) => rsx! {
                    p { role: "status", class: "text-sm text-muted-foreground", {t("settings.usage.saved")} }
                },
                Some(Err(why)) => rsx! { Failure { text: Some(why) } },
                None => rsx! {},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_amount_is_no_cap_and_a_negative_one_is_refused() {
        assert_eq!(amount("  "), Ok(None));
        assert_eq!(amount("12.5"), Ok(Some(12.5)));
        assert_eq!(amount("0"), Ok(Some(0.0)));
        assert_eq!(amount("-1"), Err(()));
        assert_eq!(amount("ten"), Err(()));
    }
}
