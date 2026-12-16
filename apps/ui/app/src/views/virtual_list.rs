//! A scrolling list that renders only the rows near the viewport, so a
//! transcript of thousands of entries scrolls smoothly (PRD addendum §3:
//! long lists are virtualized). Rows measure themselves as they render;
//! rows not yet seen count at an estimated height. The list can follow
//! its end while new rows stream in, and keeps its place when rows are
//! added above it.

use std::collections::HashMap;
use std::rc::Rc;

use components::icon::{Icon, IconType};
use dioxus::html::ScrollBehavior;
use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;

use crate::i18n::t;

/// The rows to render and the space that stands in for the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub start: usize,
    pub end: usize,
    /// Height of the rows before `start`.
    pub before: f64,
    /// Height of the rows from `end` on.
    pub after: f64,
}

/// Where each row starts: `n + 1` offsets, the last being the total.
pub fn offsets(heights: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut out = vec![0.0];
    let mut total = 0.0;
    for height in heights {
        total += height;
        out.push(total);
    }
    out
}

/// The rows that meet `[top - overscan, top + viewport + overscan)`.
pub fn window(offsets: &[f64], top: f64, viewport: f64, overscan: f64) -> Window {
    let n = offsets.len().saturating_sub(1);
    if n == 0 {
        return Window {
            start: 0,
            end: 0,
            before: 0.0,
            after: 0.0,
        };
    }
    let low = (top - overscan).max(0.0);
    let high = top + viewport + overscan;
    let starts = &offsets[..n];
    // The last row that starts at or above `low`.
    let start = starts.partition_point(|&o| o <= low).saturating_sub(1);
    // Every row that starts above `high`.
    let end = starts.partition_point(|&o| o < high).max(start + 1).min(n);
    Window {
        start,
        end,
        before: offsets[start],
        after: offsets[n] - offsets[end],
    }
}

/// How close to the end, in pixels, still counts as at the end.
const END_SLACK: f64 = 48.0;

/// A virtualized, scrolling column of `count` rows. `key_of` names each
/// row so its measured height survives rows being added; `row` renders
/// it. `row_class` spaces rows, since the column itself has no gap.
#[component]
pub fn VirtualList(
    count: ReadSignal<usize>,
    key_of: Callback<usize, String>,
    row: Callback<usize, Element>,
    #[props(default = 96.0)] estimate: f64,
    /// Keep the end in view while rows grow, unless the user scrolled up.
    #[props(default)]
    follow: bool,
    #[props(into)] label: String,
    #[props(into, default)] class: String,
    #[props(into, default)] content_class: String,
    #[props(into, default)] row_class: String,
    header: Option<Element>,
    footer: Option<Element>,
) -> Element {
    let heights = use_signal(HashMap::<String, f64>::new);
    let mut top = use_signal(|| 0.0_f64);
    let mut viewport = use_signal(|| 1000.0_f64);
    let mut header_height = use_signal(|| 0.0_f64);
    let mut at_end = use_signal(|| true);
    let mut container = use_signal(|| None::<Rc<MountedData>>);
    let mut first = use_signal(|| None::<String>);

    let n = count();
    let keys: Vec<String> = (0..n).map(|i| key_of.call(i)).collect();
    let offsets = {
        let known = heights.read();
        offsets(
            keys.iter()
                .map(|key| known.get(key).copied().unwrap_or(estimate)),
        )
    };
    let span = viewport();
    let shown = window(
        &offsets,
        (top() - header_height()).max(0.0),
        span,
        span.max(400.0),
    );

    // Follow the end as rows arrive or grow; keep the place when rows are
    // added above the first one.
    use_effect(move || {
        let _ = heights.read();
        let n = count();
        let now_first = (n > 0).then(|| key_of.call(0));
        let before = first.peek().clone();
        if now_first != before {
            first.set(now_first);
        }
        let Some(element) = container.peek().clone() else {
            return;
        };
        if follow && *at_end.peek() {
            spawn(async move {
                let _ = element
                    .scroll(
                        PixelsVector2D::new(0.0, f64::MAX / 4.0),
                        ScrollBehavior::Instant,
                    )
                    .await;
            });
            return;
        }
        let Some(before) = before else { return };
        let known = heights.peek();
        let mut added = 0.0;
        for i in 0..n {
            let key = key_of.call(i);
            if key == before {
                if i > 0 {
                    let to = *top.peek() + added;
                    spawn(async move {
                        let _ = element
                            .scroll(PixelsVector2D::new(0.0, to), ScrollBehavior::Instant)
                            .await;
                    });
                }
                break;
            }
            added += known.get(&key).copied().unwrap_or(estimate);
        }
    });

    let to_end = move |_| {
        if let Some(element) = container.peek().clone() {
            spawn(async move {
                let _ = element
                    .scroll(
                        PixelsVector2D::new(0.0, f64::MAX / 4.0),
                        ScrollBehavior::Smooth,
                    )
                    .await;
            });
        }
    };

    rsx! {
        div { class: tw_merge::tw_merge!("relative flex min-h-0 flex-col", class),
            div {
                role: "log",
                aria_label: "{label}",
                class: "min-h-0 flex-1 overflow-y-auto [overflow-anchor:none]",
                onmounted: move |event: MountedEvent| async move {
                    let element = event.data();
                    if let Ok(rect) = element.get_client_rect().await
                        && rect.size.height > 0.0
                    {
                            viewport.set(rect.size.height);
                    }
                    container.set(Some(element));
                },
                onscroll: move |event: ScrollEvent| {
                    let data = event.data();
                    let scrolled = data.scroll_top();
                    let client = f64::from(data.client_height());
                    top.set(scrolled);
                    if client > 0.0 {
                        viewport.set(client);
                    }
                    let end = f64::from(data.scroll_height()) - scrolled - client < END_SLACK;
                    if end != *at_end.peek() {
                        at_end.set(end);
                    }
                },
                div { class: content_class,
                    div {
                        onresize: move |event: ResizeEvent| {
                            if let Ok(size) = event.data().get_border_box_size()
                                && (size.height - *header_height.peek()).abs() > 0.5
                            {
                                    header_height.set(size.height);
                            }
                        },
                        {header}
                    }
                    div { style: "height: {shown.before}px", "aria-hidden": "true" }
                    for i in shown.start..shown.end {
                        Measured {
                            key: "{keys[i]}",
                            id: keys[i].clone(),
                            heights,
                            class: row_class.clone(),
                            {row.call(i)}
                        }
                    }
                    div { style: "height: {shown.after}px", "aria-hidden": "true" }
                    {footer}
                }
            }
            if !at_end() && n > 0 {
                button {
                    r#type: "button",
                    aria_label: t("aiElements.messageScroller.scrollToEnd"),
                    class: "absolute bottom-3 left-1/2 inline-flex size-8 -translate-x-1/2 items-center justify-center rounded-full border bg-background shadow-sm hover:bg-muted",
                    onclick: to_end,
                    Icon { icon: IconType::ArrowDown, class: "size-4" }
                }
            }
        }
    }
}

/// A row that records its rendered height under `id`.
#[component]
fn Measured(
    id: String,
    heights: Signal<HashMap<String, f64>>,
    class: String,
    children: Element,
) -> Element {
    rsx! {
        div {
            class,
            onresize: move |event: ResizeEvent| {
                let Ok(size) = event.data().get_border_box_size() else {
                    return;
                };
                let changed = heights
                    .peek()
                    .get(&id)
                    .is_none_or(|old| (old - size.height).abs() > 0.5);
                if changed {
                    heights.write().insert(id.clone(), size.height);
                }
            },
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_covers_the_viewport_and_its_overscan() {
        let offsets = offsets(std::iter::repeat_n(100.0, 100));
        let shown = window(&offsets, 1_000.0, 500.0, 200.0);
        assert_eq!((shown.start, shown.end), (8, 17));
        assert_eq!(shown.before, 800.0);
        assert_eq!(shown.after, 8_300.0);
    }

    #[test]
    fn a_window_clamps_at_both_ends() {
        let offsets = offsets([50.0, 50.0, 50.0]);
        let shown = window(&offsets, 0.0, 1_000.0, 400.0);
        assert_eq!((shown.start, shown.end), (0, 3));
        assert_eq!((shown.before, shown.after), (0.0, 0.0));
        let past = window(&offsets, 10_000.0, 100.0, 0.0);
        assert_eq!((past.start, past.end), (2, 3));
        let empty = window(&[0.0], 0.0, 100.0, 0.0);
        assert_eq!((empty.start, empty.end), (0, 0));
    }

    #[test]
    fn ten_thousand_rows_render_only_a_window() {
        fn app() -> Element {
            let count = use_signal(|| 10_000_usize);
            rsx! {
                VirtualList {
                    count,
                    key_of: move |i: usize| format!("r{i}"),
                    row: move |i: usize| rsx! {
                        p { "data-row": "{i}", "{i}" }
                    },
                    label: "rows",
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let rows = html.matches("data-row=").count();
        assert!(rows > 5 && rows < 40, "rendered {rows} rows");
        assert!(html.contains("data-row=\"0\""));
        assert!(!html.contains("data-row=\"9999\""));
    }
}
