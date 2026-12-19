//! Model Statistics on the Usage page (PRD 2.0 §7, #477): each model's
//! calls, tokens in and out, and average latency over 7 or 30 days, local
//! models included.

use dioxus::prelude::*;
use protocol::types::{ModelStat, ModelStats};

use super::{NOTE, SMALL};
use crate::host::use_host;
use crate::i18n::{count, t};
use crate::messages::host_error;
use crate::settings::Failure;
use crate::stats::{format_k_tokens, format_ms};

const TAB: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs hover:bg-muted";
const TAB_ON: &str = "inline-flex h-7 items-center rounded-md bg-secondary px-2.5 text-xs font-medium text-secondary-foreground";

/// Where the host serves the statistics for `days`.
pub fn stats_path(days: u32) -> String {
    format!("/api/stats/models?days={days}")
}

/// The model's name with where it runs.
fn model_label(stat: &ModelStat) -> String {
    if stat.provider.is_empty() {
        stat.model.clone()
    } else {
        format!("{} · {}", stat.provider, stat.model) // i18n: not translatable (ids)
    }
}

#[component]
pub fn ModelStatsSection() -> Element {
    let host = use_host();
    let mut days = use_signal(|| 7u32);
    let stats = use_resource(move || {
        let host = host.clone();
        let days = days();
        async move { host.get::<ModelStats>(&stats_path(days)).await }
    });
    rsx! {
        section { "aria-labelledby": "model-stats", class: "flex flex-col gap-3", "data-section": "model-stats",
            div { class: "flex items-center gap-2",
                h3 { id: "model-stats", class: "font-medium", {t("usage.models.title")} }
                div { class: "ml-auto flex gap-1", role: "group",
                    for (n, label) in [(7u32, "usage.models.week"), (30, "usage.models.month")] {
                        button {
                            r#type: "button",
                            class: if days() == n { TAB_ON } else { TAB },
                            "aria-pressed": days() == n,
                            onclick: move |_| days.set(n),
                            {t(label)}
                        }
                    }
                }
            }
            match &*stats.read() {
                None => rsx! { p { class: NOTE, {t("common.loading")} } },
                Some(Err(err)) => rsx! { Failure { text: Some(host_error(err)) } },
                Some(Ok(stats)) if stats.models.is_empty() => rsx! {
                    p { class: NOTE, {t("usage.models.none")} }
                },
                Some(Ok(stats)) => rsx! { ModelTable { models: stats.models.clone() } },
            }
        }
    }
}

#[component]
fn ModelTable(models: Vec<ModelStat>) -> Element {
    rsx! {
        div { class: "overflow-x-auto",
            table { class: "w-full text-sm",
                thead {
                    tr { class: "text-left {SMALL}",
                        th { class: "py-1 pr-3 font-medium", {t("usage.models.model")} }
                        th { class: "py-1 pr-3 text-right font-medium", {t("usage.models.calls")} }
                        th { class: "py-1 pr-3 text-right font-medium", {t("usage.models.tokensIn")} }
                        th { class: "py-1 pr-3 text-right font-medium", {t("usage.models.tokensOut")} }
                        th { class: "py-1 pr-3 text-right font-medium", {t("usage.models.latency")} }
                        th { class: "py-1 text-right font-medium", {t("usage.models.firstToken")} }
                    }
                }
                tbody {
                    for stat in models {
                        tr { class: "border-t", key: "{stat.provider}/{stat.model}",
                            td { class: "py-1.5 pr-3",
                                span { class: "font-mono text-xs", {model_label(&stat)} }
                                if stat.local {
                                    span { class: "ml-2 rounded bg-muted px-1 text-[10px] text-muted-foreground",
                                        {t("usage.models.local")}
                                    }
                                }
                            }
                            td { class: "py-1.5 pr-3 text-right tabular-nums", {count(stat.calls)} }
                            td { class: "py-1.5 pr-3 text-right tabular-nums", {format_k_tokens(stat.input)} }
                            td { class: "py-1.5 pr-3 text-right tabular-nums", {format_k_tokens(stat.output)} }
                            td { class: "py-1.5 pr-3 text-right tabular-nums", {format_ms(stat.avg_latency_ms)} }
                            td { class: "py-1.5 text-right tabular-nums", {format_ms(stat.avg_first_token_ms)} }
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
    fn the_period_goes_to_the_host() {
        assert_eq!(stats_path(30), "/api/stats/models?days=30");
    }

    #[test]
    fn the_table_marks_local_models() {
        fn app() -> Element {
            rsx! {
                ModelTable {
                    models: vec![
                        ModelStat {
                            provider: "ollama".into(),
                            model: "llama3".into(),
                            local: true,
                            calls: 3,
                            input: 1200,
                            output: 300,
                            avg_latency_ms: Some(850),
                            ..Default::default()
                        },
                    ],
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("ollama · llama3"), "{html}");
        assert!(html.contains(&t("usage.models.local")), "{html}");
        assert!(html.contains("850"), "{html}");
    }
}
