//! The Kanban board (#488): a column for each state, and cards that move
//! between columns to change their state.

use dioxus::prelude::*;
use std::collections::HashMap;

use protocol::types::{WorkItem, WorkItemPullRequest, WorkItemSession, WorkItemState};

use super::sessions::{PullRequestStatus, SessionsSummary};
use super::{PullRequestLink, priority_label, state_label};
use crate::i18n::{t, tf};
use crate::settings::{Failure, INPUT, Load};

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const CHIP: &str = "rounded-full border px-2 py-0.5 text-xs";

/// The items in `state`, in the order they came.
pub fn column(items: &[WorkItem], state: WorkItemState) -> Vec<WorkItem> {
    items.iter().filter(|i| i.state == state).cloned().collect()
}

/// The board as it loaded. `onmove` gets an item's id and the state it
/// was moved to; dropping a card in its own column does nothing.
#[component]
pub fn WorkBoard(
    items: Load<Vec<WorkItem>>,
    selected: Option<String>,
    onselect: EventHandler<String>,
    onmove: EventHandler<(String, WorkItemState)>,
    /// The sessions started from the items (#489).
    #[props(default)]
    sessions: Vec<WorkItemSession>,
    /// Each item's pull request as GitHub reports it, by item id.
    #[props(default)]
    pull_requests: HashMap<String, WorkItemPullRequest>,
) -> Element {
    let mut dragging = use_signal(|| None::<(String, WorkItemState)>);
    let mut over = use_signal(|| None::<WorkItemState>);
    let all = match items {
        Load::Reading => return rsx! { p { class: NOTE, {t("work.page.reading")} } },
        Load::Failed(why) => return rsx! { Failure { text: Some(why) } },
        Load::Ready(all) => all,
    };
    rsx! {
        div { class: "flex min-h-0 gap-3 overflow-x-auto pb-2", "data-layout": "board",
            for state in WorkItemState::ALL {
                section {
                    key: "{state.as_str()}",
                    "data-column": state.as_str(),
                    "aria-label": state_label(state),
                    class: if over() == Some(state) {
                        "flex w-64 shrink-0 flex-col gap-2 rounded-md border border-primary bg-muted/60 p-2"
                    } else {
                        "flex w-64 shrink-0 flex-col gap-2 rounded-md border bg-muted/30 p-2"
                    },
                    ondragover: move |e| {
                        e.prevent_default();
                        if over() != Some(state) {
                            over.set(Some(state));
                        }
                    },
                    ondragleave: move |_| {
                        if over() == Some(state) {
                            over.set(None);
                        }
                    },
                    ondrop: move |e| {
                        e.prevent_default();
                        over.set(None);
                        if let Some((id, from)) = dragging.take()
                            && from != state
                        {
                            onmove.call((id, state));
                        }
                    },
                    h3 { class: "flex items-center justify-between px-1 text-xs font-semibold uppercase text-muted-foreground",
                        {state_label(state)}
                        span { class: "font-normal", {column(&all, state).len().to_string()} }
                    }
                    for item in column(&all, state) {
                        WorkCard {
                            key: "{item.id}",
                            open: selected.as_deref() == Some(item.id.as_str()),
                            sessions: sessions.iter().filter(|s| s.work_item_id == item.id).cloned().collect::<Vec<_>>(),
                            pull_request: pull_requests.get(&item.id).cloned(),
                            item: item.clone(),
                            onselect,
                            onmove,
                            ondragstart: move |id: String| dragging.set(Some((id, state))),
                            ondragend: move |_| {
                                dragging.set(None);
                                over.set(None);
                            },
                        }
                    }
                }
            }
        }
    }
}

/// One card. It drags to another column, and its state menu moves it
/// from the keyboard.
#[component]
fn WorkCard(
    item: WorkItem,
    open: bool,
    onselect: EventHandler<String>,
    onmove: EventHandler<(String, WorkItemState)>,
    ondragstart: EventHandler<String>,
    ondragend: EventHandler<()>,
    #[props(default)] sessions: Vec<WorkItemSession>,
    #[props(default)] pull_request: Option<WorkItemPullRequest>,
) -> Element {
    let id = item.id.clone();
    let drag_id = item.id.clone();
    let move_id = item.id.clone();
    let current = item.state;
    let number = item.number.to_string();
    rsx! {
        article {
            class: "flex cursor-grab flex-col gap-2 rounded-md border bg-background p-2 shadow-xs aria-selected:ring-2 aria-selected:ring-primary",
            draggable: "true",
            "aria-selected": open,
            "data-card": "{item.id}",
            ondragstart: move |_| ondragstart.call(drag_id.clone()),
            ondragend: move |_| ondragend.call(()),
            onclick: move |_| onselect.call(id.clone()),
            div { class: "flex items-center justify-between gap-2",
                span { class: SMALL, {tf("work.item.number", &[("number", &number)])} }
                span { class: SMALL, {priority_label(item.priority)} }
            }
            p { class: "text-sm font-medium", "{item.title}" }
            if !item.labels.is_empty() {
                div { class: "flex flex-wrap gap-1",
                    for label in item.labels.iter() {
                        span { key: "{label}", class: CHIP, "{label}" }
                    }
                }
            }
            if let Some(pr) = pull_request.clone() {
                PullRequestStatus { pull_request: pr }
            }
            SessionsSummary { sessions }
            if item.pull_request.is_some() || item.agent.is_some() {
                div { class: "flex flex-wrap items-center gap-2",
                    if pull_request.is_none() {
                        PullRequestLink { pull_request: item.pull_request.clone() }
                    }
                    if let Some(agent) = item.agent.clone() {
                        span { class: SMALL, "data-agent": "{agent}", {tf("work.board.agent", &[("agent", &agent)])} }
                    }
                }
            }
            label { onclick: |e| e.stop_propagation(),
                span { class: "sr-only", {tf("work.board.moveItem", &[("number", &number)])} }
                select {
                    class: "{INPUT} h-7 text-xs",
                    onchange: move |e| {
                        if let Some(state) = WorkItemState::parse(&e.value())
                            && state != current
                        {
                            onmove.call((move_id.clone(), state));
                        }
                    },
                    for state in WorkItemState::ALL {
                        option { key: "{state.as_str()}", value: state.as_str(), selected: state == current,
                            {state_label(state)}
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
    use protocol::types::WorkItemPriority;

    fn item(number: i64, state: WorkItemState) -> WorkItem {
        WorkItem {
            id: format!("w{number}"),
            number,
            title: format!("card {number}"),
            description: String::new(),
            state,
            priority: WorkItemPriority::High,
            labels: vec!["api".into()],
            start_date: None,
            due_date: None,
            estimate: None,
            item_type: "task".into(),
            project_id: None,
            state_id: None,
            pull_request: (number == 1).then(|| "https://github.com/o/r/pull/12".into()),
            agent: (number == 1).then(|| "Builder".into()),
            created_at: 0,
            updated_at: 0,
            properties: Default::default(),
            customer_ids: Vec::new(),
        }
    }

    #[test]
    fn every_state_has_a_column_with_its_cards() {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            items: Vec<WorkItem>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                WorkBoard {
                    items: Load::Ready(p.items),
                    selected: None,
                    onselect: |_| {},
                    onmove: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(
            app,
            P {
                items: vec![item(1, WorkItemState::Todo), item(2, WorkItemState::Done)],
            },
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let mut last = 0;
        for state in WorkItemState::ALL {
            let at = html
                .find(&format!("data-column=\"{}\"", state.as_str()))
                .unwrap_or_else(|| panic!("no column for {}", state.as_str()));
            assert!(at > last);
            last = at;
        }
        let todo = html.find("data-column=\"todo\"").unwrap();
        let done = html.find("data-column=\"done\"").unwrap();
        let first = html.find("data-card=\"w1\"").unwrap();
        let second = html.find("data-card=\"w2\"").unwrap();
        assert!(todo < first && first < done && done < second, "{html}");
        assert!(html.contains("draggable=\"true\""), "{html}");
        assert!(html.contains(">#12<"), "{html}");
        assert!(
            html.contains("href=\"https://github.com/o/r/pull/12\""),
            "{html}"
        );
        assert!(html.contains("data-agent=\"Builder\""), "{html}");
    }

    #[test]
    fn a_column_keeps_only_its_state() {
        let items = vec![
            item(1, WorkItemState::Todo),
            item(2, WorkItemState::Done),
            item(3, WorkItemState::Todo),
        ];
        let numbers: Vec<i64> = column(&items, WorkItemState::Todo)
            .iter()
            .map(|i| i.number)
            .collect();
        assert_eq!(numbers, vec![1, 3]);
        assert!(column(&items, WorkItemState::Backlog).is_empty());
    }
}
