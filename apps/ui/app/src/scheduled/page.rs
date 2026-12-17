//! The rail's Scheduled section: every schedule with its repeat rule and
//! next run, a form to create one, and actions to run, pause, resume, edit
//! or delete each.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    ChatFolder, CreateFromTemplateRequest, CreateScheduleRequest, ModelCatalog, Schedule,
    ScheduleState, ScheduleTemplate, UpdateScheduleRequest,
};

use super::form::ScheduleForm;
use super::history::RunHistory;
use super::{describe_rule, describe_target, model_name};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::messages::host_error;
use crate::session::lists::folders;
use crate::settings::{DANGER, Failure, GHOST, Load, OUTLINE, PRIMARY, use_load};
use crate::shell::encode;
use crate::views::modal::{BUTTON, Modal};
use transport::{Connector, DefaultConnector};

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const BADGE: &str = "inline-flex items-center rounded-md bg-secondary px-1.5 py-0.5 text-[11px] font-normal text-secondary-foreground";
const NAME: &str = "truncate";
/// How often the open page reads the list again.
const LIST_REFRESH: std::time::Duration = std::time::Duration::from_secs(15);
// i18n: not translatable (the host's id for the Daily Digest template).
const DAILY_DIGEST: &str = "daily_digest";
/// The host's action that ends a task.
const END: &str = "end";

/// Whether the catalogue has no model to run a schedule with.
fn no_provider(catalog: &ModelCatalog) -> bool {
    catalog.default.is_none() || catalog.providers.is_empty()
}

#[component]
pub fn SchedulesPage() -> Element {
    let host = use_host();
    let (catalog, _) = use_load::<ModelCatalog>("/api/models");
    let (templates, _) = use_load::<Vec<ScheduleTemplate>>("/api/schedules/templates");
    let mut schedules = use_signal(|| Load::<Vec<Schedule>>::Reading);
    let mut folder_list = use_signal(Vec::<ChatFolder>::new);
    let mut creating = use_signal(|| false);
    let mut editing = use_signal(|| None::<String>);
    let mut saving = use_signal(|| false);
    let mut save_error = use_signal(|| None::<String>);
    let mut action_error = use_signal(|| None::<String>);
    let mut history_of = use_signal(|| None::<String>);
    let mut history_version = use_signal(|| 0u32);
    let mut deleting = use_signal(|| None::<Schedule>);

    let read_host = host.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        async move {
            schedules.set(match host.get::<Vec<Schedule>>("/api/schedules").await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
            // Without the folders the form only offers no folder.
            if let Ok(found) = folders(&host).await {
                folder_list.set(found);
            }
        }
    });

    // Re-read the list while the page is open, so runs the host starts, the
    // next times it moves and tasks that end show without a reload.
    let poll_host = host.clone();
    let _live = use_resource(move || {
        let host = poll_host.clone();
        async move {
            let timer = DefaultConnector::default();
            loop {
                timer.sleep(LIST_REFRESH).await;
                let Ok(found) = host.get::<Vec<Schedule>>("/api/schedules").await else {
                    continue;
                };
                let changed = match &*schedules.peek() {
                    Load::Ready(shown) => shown != &found,
                    _ => true,
                };
                if changed {
                    schedules.set(Load::Ready(found));
                    *history_version.write() += 1;
                }
            }
        }
    });

    let mut replace = move |saved: Schedule| {
        if let Load::Ready(all) = &mut *schedules.write() {
            if let Some(slot) = all.iter_mut().find(|s| s.id == saved.id) {
                *slot = saved;
            } else {
                all.push(saved);
            }
        }
    };
    let mut close_form = move || {
        creating.set(false);
        editing.set(None);
        save_error.set(None);
    };

    let save_host = host.clone();
    let save = move |body: CreateScheduleRequest| {
        let host = save_host.clone();
        let editing_id = editing();
        saving.set(true);
        save_error.set(None);
        spawn(async move {
            let result = match &editing_id {
                Some(id) => {
                    let update = UpdateScheduleRequest {
                        name: Some(body.name),
                        prompt: Some(body.prompt),
                        rule: Some(body.rule),
                        model: Some(body.model),
                        folder_id: Some(body.folder_id),
                        target: body.target,
                    };
                    host.patch::<_, Schedule>(&format!("/api/schedules/{}", encode(id)), &update)
                        .await
                }
                None => host.post::<_, Schedule>("/api/schedules", &body).await,
            };
            match result {
                Ok(saved) => {
                    replace(saved);
                    close_form();
                }
                Err(e) => save_error.set(Some(host_error(&e))),
            }
            saving.set(false);
        });
    };

    let run_host = host.clone();
    let run_now = move |id: String| {
        let host = run_host.clone();
        action_error.set(None);
        spawn(async move {
            let path = format!("/api/schedules/{}/run", encode(&id));
            match host.post_empty(&path).await {
                Ok(()) => {
                    history_of.set(Some(id));
                    *history_version.write() += 1;
                }
                Err(e) => action_error.set(Some(host_error(&e))),
            }
        });
    };
    let pause_host = host.clone();
    let set_state = move |(id, verb): (String, &'static str)| {
        let host = pause_host.clone();
        action_error.set(None);
        spawn(async move {
            let path = format!("/api/schedules/{}/{verb}", encode(&id));
            match host.post_for::<Schedule>(&path).await {
                Ok(saved) => replace(saved),
                Err(e) => action_error.set(Some(host_error(&e))),
            }
        });
    };
    let remove_host = host.clone();
    let remove = move |_| {
        let Some(schedule) = deleting() else {
            return;
        };
        deleting.set(None);
        let host = remove_host.clone();
        action_error.set(None);
        spawn(async move {
            match host
                .delete(&format!("/api/schedules/{}", encode(&schedule.id)))
                .await
            {
                Ok(()) => {
                    if let Load::Ready(all) = &mut *schedules.write() {
                        all.retain(|s| s.id != schedule.id);
                    }
                }
                Err(e) => action_error.set(Some(host_error(&e))),
            }
        });
    };

    let catalog_now = catalog();
    let ready_catalog = catalog_now.ready().cloned();
    let missing_provider = ready_catalog.as_ref().is_some_and(no_provider);
    let can_create = !creating() && ready_catalog.is_some() && !missing_provider;
    let catalog_error = match &catalog_now {
        Load::Failed(e) => Some(e.clone()),
        _ => None,
    };
    let list = schedules();
    let folders_now = folder_list();

    let mut rows: Vec<Element> = Vec::new();
    if let Load::Ready(all) = &list {
        for schedule in all {
            let open = history_of.read().as_deref() == Some(schedule.id.as_str());
            if editing.read().as_deref() == Some(schedule.id.as_str())
                && let Some(catalog) = &ready_catalog
            {
                let save = save.clone();
                rows.push(rsx! {
                    li { key: "{schedule.id}",
                        ScheduleForm {
                            catalog: catalog.clone(),
                            folders: folders_now.clone(),
                            initial: Some(schedule.clone()),
                            saving: saving(),
                            error: save_error(),
                            onsubmit: save,
                            oncancel: move |_| close_form(),
                        }
                    }
                });
                continue;
            }
            let mut run_now = run_now.clone();
            let mut set_state = set_state.clone();
            let id = schedule.id.clone();
            let toggle_id = schedule.id.clone();
            let edit_id = schedule.id.clone();
            let to_delete = schedule.clone();
            rows.push(rsx! {
                ScheduleItem {
                    key: "{schedule.id}",
                    schedule: schedule.clone(),
                    model: model_name(ready_catalog.as_ref(), &schedule.model),
                    history_open: open,
                    history_version: history_version(),
                    ontogglehistory: move |_| {
                        let next = if open { None } else { Some(toggle_id.clone()) };
                        history_of.set(next);
                    },
                    onrunnow: move |_| run_now(id.clone()),
                    onstate: move |change: (String, &'static str)| set_state(change),
                    onedit: move |_| {
                        creating.set(false);
                        save_error.set(None);
                        editing.set(Some(edit_id.clone()));
                    },
                    ondelete: move |_| deleting.set(Some(to_delete.clone())),
                }
            });
        }
    }

    let empty = matches!(&list, Load::Ready(all) if all.is_empty()) && !creating();
    let save_new = save.clone();
    let template_host = host.clone();
    let add_template = move |id: String| {
        let host = template_host.clone();
        let Some(model) = catalog().ready().and_then(|c| c.default.clone()) else {
            return;
        };
        action_error.set(None);
        spawn(async move {
            let path = format!("/api/schedules/templates/{}", encode(&id));
            let body = CreateFromTemplateRequest {
                model,
                folder_id: None,
            };
            match host.post::<_, Schedule>(&path, &body).await {
                Ok(saved) => replace(saved),
                Err(e) => action_error.set(Some(host_error(&e))),
            }
        });
    };
    let template_list = match templates() {
        Load::Ready(found) if can_create => found,
        _ => Vec::new(),
    };

    rsx! {
        main { class: "mx-auto flex w-full max-w-3xl flex-col gap-4 overflow-y-auto px-4 py-6",
            div { class: "flex items-center justify-between gap-2",
                div {
                    h2 { class: "text-xl font-semibold", {t("scheduled.schedulesPage.scheduled")} }
                    p { class: NOTE, {t("scheduled.schedulesPage.eachRunStartsANew")} }
                }
                if can_create {
                    button {
                        r#type: "button",
                        class: PRIMARY,
                        onclick: move |_| {
                            editing.set(None);
                            save_error.set(None);
                            creating.set(true);
                        },
                        Icon { icon: IconType::Plus, class: "size-4" }
                        {t("scheduled.schedulesPage.newSchedule")}
                    }
                }
            }
            Failure { text: catalog_error }
            if missing_provider {
                section { class: "flex flex-col gap-3 rounded-lg border p-4",
                    p { class: NOTE, {t("sandbox.newSessionForm.noModelProviderIsConfigured")} }
                    div {
                        Link {
                            class: PRIMARY,
                            to: Route::Settings { section: "providers".into() },
                            {t("sandbox.newSessionForm.openSettings")}
                        }
                    }
                }
            }
            if !template_list.is_empty() {
                section {
                    "aria-label": t("scheduled.templates.title"),
                    class: "flex flex-col gap-2",
                    h3 { class: "text-sm font-medium", {t("scheduled.templates.title")} }
                    for template in template_list {
                        TemplateRow {
                            key: "{template.id}",
                            template: template.clone(),
                            onadd: {
                                let mut add_template = add_template.clone();
                                move |id: String| add_template(id)
                            },
                        }
                    }
                }
            }
            if creating() {
                if let Some(catalog) = ready_catalog.clone() {
                    ScheduleForm {
                        catalog,
                        folders: folders_now.clone(),
                        initial: None,
                        saving: saving(),
                        error: save_error(),
                        onsubmit: save_new,
                        oncancel: move |_| close_form(),
                    }
                }
            }
            Failure { text: action_error() }
            match &list {
                Load::Failed(e) => rsx! { p { class: "text-sm text-destructive", "{e}" } },
                Load::Reading => rsx! { p { class: NOTE, {t("scheduled.schedulesPage.loadingSchedules")} } },
                Load::Ready(_) => rsx! {},
            }
            if empty {
                div { class: "flex flex-col items-center gap-2 py-10 text-center text-sm text-muted-foreground",
                    Icon { icon: IconType::Calendar, class: "size-8" }
                    {t("scheduled.schedulesPage.noSchedulesYetCreateOne")}
                }
            }
            if !rows.is_empty() {
                ul {
                    "aria-label": t("scheduled.schedulesPage.schedules"),
                    class: "flex flex-col gap-2",
                    {rows.iter().cloned()}
                }
            }
            if let Some(schedule) = deleting() {
                Modal {
                    title: tf("scheduled.schedulesPage.deleteTheSchedule", &[("name", &schedule.name)]),
                    description: t("scheduled.schedulesPage.itStopsRunningAndIts"),
                    onclose: move |_| deleting.set(None),
                    footer: rsx! {
                        button { r#type: "button", class: BUTTON, onclick: move |_| deleting.set(None), {t("common.cancel")} }
                        button { r#type: "button", class: DANGER, onclick: remove, {t("common.delete")} }
                    },
                }
            }
        }
    }
}

/// One schedule: what it runs, when, and its actions.
/// A template's name and what it does, in the user's language.
fn template_words(template: &ScheduleTemplate) -> (String, String) {
    match template.id.as_str() {
        DAILY_DIGEST => (
            t("scheduled.templates.dailyDigest"),
            t("scheduled.templates.dailyDigestHint"),
        ),
        _ => (template.name.clone(), template.description.clone()),
    }
}

/// One template, with a button that makes a task from it.
#[component]
fn TemplateRow(template: ScheduleTemplate, onadd: EventHandler<String>) -> Element {
    let (name, hint) = template_words(&template);
    let id = template.id.clone();
    rsx! {
        div { class: "flex items-center justify-between gap-3 rounded-lg border p-3",
            div { class: "flex min-w-0 flex-col gap-0.5",
                p { class: "text-sm font-medium", "{name}" }
                p { class: SMALL, "{hint}" }
            }
            button {
                r#type: "button",
                class: OUTLINE,
                "aria-label": tf("scheduled.templates.add", &[("name", &name)]),
                onclick: move |_| onadd.call(id.clone()),
                {t("scheduled.templates.add2")}
            }
        }
    }
}

#[component]
fn ScheduleItem(
    schedule: Schedule,
    model: String,
    history_open: bool,
    history_version: u32,
    ontogglehistory: EventHandler<()>,
    onrunnow: EventHandler<()>,
    onstate: EventHandler<(String, &'static str)>,
    onedit: EventHandler<()>,
    ondelete: EventHandler<()>,
) -> Element {
    let name = schedule.name.clone();
    let id = schedule.id.clone();
    let paused = schedule.state == ScheduleState::Paused;
    let ended = schedule.state == ScheduleState::Ended;
    let active = schedule.state == ScheduleState::Active;
    let toggle = if paused { "resume" } else { "pause" };
    let end_id = id.clone();
    let pause_label = if paused {
        tf("scheduled.schedulesPage.resume", &[("name", &name)])
    } else {
        tf("scheduled.schedulesPage.pause", &[("name", &name)])
    };
    let pause_text = if paused {
        t("scheduled.schedulesPage.resume2")
    } else {
        t("scheduled.schedulesPage.pause2")
    };
    let history_text = if history_open {
        t("scheduled.schedulesPage.hideHistory")
    } else {
        t("scheduled.schedulesPage.history")
    };
    rsx! {
        li { class: "flex flex-col gap-2 rounded-lg border p-3",
            div { class: "flex flex-wrap items-start justify-between gap-2",
                div { class: "flex min-w-0 flex-1 flex-col gap-1",
                    p { class: "flex items-center gap-2 text-sm font-medium",
                        span { class: NAME, "{name}" }
                        if paused {
                            span { class: BADGE, {t("scheduled.schedulesPage.paused")} }
                        }
                        if ended {
                            span { class: BADGE, {t("scheduled.schedulesPage.ended")} }
                        }
                    }
                    p { class: "line-clamp-2 text-xs text-muted-foreground", "{schedule.prompt}" }
                    p { class: SMALL, "{describe_rule(&schedule.rule)} · {model} · {describe_target(&schedule.target)}" }
                    p { class: "text-xs",
                        match schedule.next_run_at {
                            None if ended => rsx! {
                                {t("scheduled.schedulesPage.endedAt")}
                                " "
                                {schedule.ended_at.map(date_time).unwrap_or_default()}
                            },
                            None if paused => rsx! { {t("scheduled.schedulesPage.noNextRunWhilePaused")} },
                            None => rsx! { {t("scheduled.schedulesPage.noMoreRuns")} },
                            Some(at) => rsx! {
                                {t("scheduled.schedulesPage.nextRun")}
                                " "
                                {date_time(at)}
                            },
                        }
                    }
                }
                div { class: "flex flex-wrap gap-1",
                    if !ended {
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            "aria-label": tf("scheduled.schedulesPage.runNow", &[("name", &name)]),
                            onclick: move |_| onrunnow.call(()),
                            {t("scheduled.schedulesPage.runNow2")}
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            "aria-label": "{pause_label}",
                            onclick: move |_| onstate.call((id.clone(), toggle)),
                            "{pause_text}"
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            "aria-label": tf("scheduled.schedulesPage.edit", &[("name", &name)]),
                            onclick: move |_| onedit.call(()),
                            {t("common.edit")}
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            "aria-label": tf("scheduled.schedulesPage.end", &[("name", &name)]),
                            onclick: move |_| onstate.call((end_id.clone(), END)),
                            {t("scheduled.schedulesPage.end2")}
                        }
                    }
                    // Only a paused or ended task can be deleted.
                    if !active {
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            "aria-label": tf("scheduled.schedulesPage.delete", &[("name", &name)]),
                            onclick: move |_| ondelete.call(()),
                            {t("common.delete")}
                        }
                    }
                }
            }
            button {
                r#type: "button",
                class: "{GHOST} self-start",
                "aria-expanded": "{history_open}",
                "aria-label": tf("scheduled.schedulesPage.runHistoryOf", &[("name", &name)]),
                onclick: move |_| ontogglehistory.call(()),
                "{history_text}"
            }
            if history_open {
                RunHistory { key: "{schedule.id}-{history_version}", schedule_id: schedule.id.clone() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalogue_without_a_default_model_has_no_provider() {
        let mut catalog = ModelCatalog {
            providers: Vec::new(),
            default: None,
        };
        assert!(no_provider(&catalog));
        catalog.default = Some(protocol::types::SessionModel {
            provider: "p".into(),
            model: "m".into(),
            effort: Default::default(),
        });
        assert!(no_provider(&catalog));
    }

    fn task(state: ScheduleState) -> Schedule {
        Schedule {
            id: "s1".into(),
            name: "Digest".into(),
            prompt: "Summarise".into(),
            rule: protocol::types::ScheduleRule::Daily { hour: 9, minute: 0 },
            model: protocol::types::SessionModel {
                provider: "p".into(),
                model: "m".into(),
                effort: Default::default(),
            },
            folder_id: None,
            paused: state == ScheduleState::Paused,
            state,
            ended_at: (state == ScheduleState::Ended).then_some(1_000),
            created_at: 0,
            rule_set_at: 0,
            next_run_at: (state == ScheduleState::Active).then_some(2_000),
            target: protocol::types::ScheduleTarget::NewOnce,
            reserved_session_id: Some("r1".into()),
            template: None,
        }
    }

    #[component]
    fn Item(schedule: Schedule) -> Element {
        rsx! {
            ScheduleItem {
                schedule,
                model: "m".to_string(),
                history_open: false,
                history_version: 0,
                ontogglehistory: |_| {},
                onrunnow: |_| {},
                onstate: |_| {},
                onedit: |_| {},
                ondelete: |_| {},
            }
        }
    }

    fn render(state: ScheduleState) -> String {
        let mut dom = VirtualDom::new_with_props(
            Item,
            ItemProps {
                schedule: task(state),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_task_shows_its_target_and_the_actions_its_state_allows() {
        let active = render(ScheduleState::Active);
        assert!(active.contains(&t("scheduled.target.newOnce")), "{active}");
        assert!(active.contains(&t("scheduled.schedulesPage.end2")));
        assert!(active.contains(&t("scheduled.schedulesPage.runNow2")));
        // An active task cannot be deleted.
        assert!(!active.contains(&t("common.delete")));

        let paused = render(ScheduleState::Paused);
        assert!(paused.contains(&t("scheduled.schedulesPage.paused")));
        assert!(paused.contains(&t("scheduled.schedulesPage.resume2")));
        assert!(paused.contains(&t("common.delete")));

        let ended = render(ScheduleState::Ended);
        assert!(ended.contains(&t("scheduled.schedulesPage.ended")));
        assert!(ended.contains(&t("common.delete")));
        for gone in [
            "scheduled.schedulesPage.runNow",
            "scheduled.schedulesPage.pause",
            "scheduled.schedulesPage.end",
            "scheduled.schedulesPage.edit",
        ] {
            let label = tf(gone, &[("name", "Digest")]);
            assert!(!ended.contains(&label), "{gone}");
        }
    }
}
