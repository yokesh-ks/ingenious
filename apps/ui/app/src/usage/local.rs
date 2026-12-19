//! This computer's RAM and GPU memory beside the local model runtimes, and
//! which of their models fit (#560). The host also warns in the inbox as a
//! run of a model that may not fit starts.

use dioxus::prelude::*;
use protocol::types::{GpuMemory, LocalMemory, LocalModelFit, LocalRuntime, MemoryAmount};

use super::{BADGE, NOTE, SMALL, Tone, tone, tone_bar, tone_text};
use crate::i18n::{number, t, tf};

/// How much of `amount` is in use, from 0 to 1.
pub fn used_share(amount: &MemoryAmount) -> f64 {
    if amount.total == 0 {
        return 0.0;
    }
    let used = amount.total.saturating_sub(amount.available);
    used as f64 / amount.total as f64
}

/// A size in gigabytes, to one decimal place.
pub fn gigabytes(bytes: u64) -> String {
    tf(
        "usage.local.gigabytes",
        &[("value", &number(bytes as f64 / 1e9, 1))],
    )
}

/// The key naming a model's fit, and its tone.
pub fn fit_key(fit: &LocalModelFit) -> (&'static str, Tone) {
    if fit.loaded {
        ("usage.local.loaded", Tone::Fine)
    } else if fit.fits {
        ("usage.local.fits", Tone::Fine)
    } else {
        ("usage.local.tooBig", Tone::Near)
    }
}

#[component]
pub fn LocalSection(memory: LocalMemory) -> Element {
    rsx! {
        section { "aria-label": t("usage.local.title"), class: "flex flex-col gap-2 rounded-lg border p-3",
            h3 { class: "font-medium", {t("usage.local.title")} }
            if let Some(ram) = memory.ram {
                MemoryRow { name: t("usage.local.ram"), amount: ram, shared: false }
            } else {
                p { class: NOTE, {t("usage.local.unknown")} }
            }
            for gpu in memory.gpus.iter() {
                GpuRow { key: "{gpu.name}", gpu: gpu.clone() }
            }
            if memory.gpus.is_empty() {
                p { class: NOTE, {t("usage.local.noGpu")} }
            }
            for runtime in memory.runtimes.iter() {
                RuntimeModels { key: "{runtime.provider}", runtime: runtime.clone() }
            }
            p { class: SMALL, {t("usage.local.estimate")} }
        }
    }
}

#[component]
fn GpuRow(gpu: GpuMemory) -> Element {
    rsx! {
        MemoryRow { name: gpu.name, amount: gpu.memory, shared: gpu.shared }
    }
}

#[component]
fn MemoryRow(name: String, amount: MemoryAmount, shared: bool) -> Element {
    let used = used_share(&amount);
    let level = tone(used * 100.0);
    let width = (used * 100.0).clamp(0.0, 100.0);
    let text = tf(
        "usage.local.free",
        &[
            ("free", &gigabytes(amount.available)),
            ("total", &gigabytes(amount.total)),
        ],
    );
    rsx! {
        div { class: "flex flex-col gap-1",
            div { class: "flex items-center justify-between gap-2 text-sm",
                span { {name.clone()} }
                span { class: "tabular-nums {tone_text(level)}", {text} }
            }
            div {
                role: "progressbar",
                "aria-label": name,
                aria_valuemin: "0",
                aria_valuemax: "100",
                aria_valuenow: "{width}",
                class: "h-2 w-full overflow-hidden rounded-full bg-secondary",
                div { class: tone_bar(level), style: "width: {width}%" }
            }
            if shared {
                p { class: SMALL, {t("usage.local.shared")} }
            }
        }
    }
}

#[component]
fn RuntimeModels(runtime: LocalRuntime) -> Element {
    let empty = if !runtime.reachable {
        Some(tf("usage.local.notReachable", &[("name", &runtime.name)]))
    } else if runtime.models.is_empty() {
        Some(tf("usage.local.noModels", &[("name", &runtime.name)]))
    } else {
        None
    };
    rsx! {
        div { class: "flex flex-col gap-1",
            h4 { class: "text-sm font-medium", {runtime.name.clone()} }
            if let Some(empty) = empty {
                p { class: NOTE, {empty} }
            }
            ul { class: "flex flex-col gap-1",
                for fit in runtime.models.iter() {
                    ModelFit { key: "{fit.model}", fit: fit.clone() }
                }
            }
        }
    }
}

#[component]
fn ModelFit(fit: LocalModelFit) -> Element {
    let (key, level) = fit_key(&fit);
    let label = t(key);
    let needs = tf("usage.local.needs", &[("size", &gigabytes(fit.needs))]);
    rsx! {
        li { class: "flex items-center justify-between gap-2 text-sm",
            span { class: "min-w-0 truncate", {fit.model.clone()} }
            span { class: "flex items-center gap-2",
                span { class: "tabular-nums {NOTE}", {needs} }
                span { class: "{BADGE} {tone_text(level)}", {label} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(loaded: bool, fits: bool) -> LocalModelFit {
        LocalModelFit {
            model: "m".into(),
            size: 1,
            needs: 2,
            loaded,
            fits,
        }
    }

    #[test]
    fn memory_in_use_is_the_total_less_what_is_available() {
        let amount = MemoryAmount {
            total: 16,
            available: 4,
        };
        assert_eq!(used_share(&amount), 0.75);
        let none = MemoryAmount {
            total: 0,
            available: 0,
        };
        assert_eq!(used_share(&none), 0.0);
    }

    #[test]
    fn a_loaded_or_fitting_model_reads_fine_and_a_big_one_reads_near() {
        assert_eq!(
            fit_key(&fit(true, true)),
            ("usage.local.loaded", Tone::Fine)
        );
        assert_eq!(fit_key(&fit(false, true)), ("usage.local.fits", Tone::Fine));
        assert_eq!(
            fit_key(&fit(false, false)),
            ("usage.local.tooBig", Tone::Near)
        );
    }
}
