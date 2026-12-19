//! A bot's routines (PRD 2.0 §9, §10, #523): scheduled tasks that deliver
//! into the bot's chat, run by the host's scheduler with the bot's model.
//! A new routine starts paused; the bot's page lists them with Resume and
//! Pause, and Scheduled shows them with every other task.

use dioxus::prelude::*;
use protocol::types::{
    CreateBotRoutine, CreateScheduleRequest, ModelCatalog, Schedule, ScheduleState,
};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::scheduled::describe_rule;
use crate::scheduled::form::ScheduleForm;
use crate::settings::{Failure, GHOST, Load, OUTLINE, use_load};
use crate::shell::encode;

// i18n: not translatable (host paths).
const MODELS: &str = "/api/models";
const SMALL: &str = "text-xs text-muted-foreground";
const BADGE: &str = "inline-flex items-center rounded-md bg-secondary px-1.5 py-0.5 text-[11px] text-secondary-foreground";

/// The path of bot `id`'s routines.
pub fn routines_path(id: &str) -> String {
    format!("/api/bots/{}/routines", encode(id))
}

/// The path that pauses or resumes schedule `id`.
pub fn toggle_path(id: &str, paused: bool) -> String {
    // i18n: not translatable (host paths).
    let action = if paused { "resume" } else { "pause" };
    format!("/api/schedules/{}/{action}", encode(id))
}

/// What a routine is made with from the schedule form: its name, prompt and
/// rule. The bot's chat and model are the host's to set.
pub fn routine_of(request: CreateScheduleRequest) -> CreateBotRoutine {
    CreateBotRoutine {
        name: request.name,
        prompt: request.prompt,
        rule: request.rule,
    }
}

#[component]
pub fn BotRoutines(bot_id: String) -> Element {
    let host = use_host();
    let (routines, mut again) = use_load::<Vec<Schedule>>(routines_path(&bot_id));
    let (catalog, _) = use_load::<ModelCatalog>(MODELS);
    let mut adding = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = routines_path(&bot_id);
    let save_host = host.clone();
    let save = move |request: CreateScheduleRequest| {
        let host = save_host.clone();
        let path = path.clone();
        let body = routine_of(request);
        spawn(async move {
            saving.set(true);
            error.set(None);
            match host.post::<_, Schedule>(&path, &body).await {
                Ok(_) => {
                    adding.set(false);
                    again += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            saving.set(false);
        });
    };
    let toggle = EventHandler::new(move |(id, paused): (String, bool)| {
        let host = host.clone();
        spawn(async move {
            error.set(None);
            match host.post_for::<Schedule>(&toggle_path(&id, paused)).await {
                Ok(_) => again += 1,
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });
    let count = match routines() {
        Load::Ready(all) => all.len(),
        _ => 0,
    };
    rsx! {
        details { class: "border-b px-4 py-2 text-sm",
            summary { class: "cursor-pointer select-none font-medium",
                {tf("bots.routines.title", &[("count", &count.to_string())])}
            }
            div { class: "flex flex-col gap-2 pt-2",
                p { class: SMALL, {t("bots.routines.about")} }
                match routines() {
                    Load::Reading => rsx! { p { class: SMALL, {t("common.loading")} } },
                    Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                    Load::Ready(all) => rsx! {
                        ul { class: "flex flex-col gap-1",
                            for routine in all {
                                RoutineRow { key: "{routine.id}", routine, ontoggle: toggle }
                            }
                        }
                    },
                }
                Failure { text: error() }
                if adding() {
                    match catalog() {
                        Load::Ready(catalog) => rsx! {
                            ScheduleForm {
                                catalog,
                                folders: Vec::new(),
                                initial: None,
                                saving: saving(),
                                error: None,
                                onsubmit: save,
                                oncancel: move |_| adding.set(false),
                                for_bot: true,
                            }
                        },
                        Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                        Load::Reading => rsx! { p { class: SMALL, {t("common.loading")} } },
                    }
                } else {
                    div { class: "flex gap-2",
                        button { class: OUTLINE, r#type: "button", onclick: move |_| adding.set(true),
                            {t("bots.routines.new")}
                        }
                        Link { class: GHOST, to: Route::Scheduled {}, {t("bots.routines.all")} }
                    }
                }
            }
        }
    }
}

#[component]
fn RoutineRow(routine: Schedule, ontoggle: EventHandler<(String, bool)>) -> Element {
    let paused = routine.state == ScheduleState::Paused;
    let ended = routine.state == ScheduleState::Ended;
    let id = routine.id.clone();
    rsx! {
        li { class: "flex flex-wrap items-center gap-2 rounded-md border px-2 py-1.5",
            span { class: "font-medium", {routine.name.clone()} }
            span { class: SMALL, {describe_rule(&routine.rule)} }
            if paused {
                span { class: BADGE, {t("scheduled.schedulesPage.paused")} }
            }
            if ended {
                span { class: BADGE, {t("scheduled.schedulesPage.ended")} }
            }
            if !ended {
                button {
                    class: "ml-auto {GHOST}",
                    r#type: "button",
                    "aria-label": if paused {
                        tf("scheduled.schedulesPage.resume", &[("name", &routine.name)])
                    } else {
                        tf("scheduled.schedulesPage.pause", &[("name", &routine.name)])
                    },
                    onclick: move |_| ontoggle.call((id.clone(), paused)),
                    if paused {
                        {t("scheduled.schedulesPage.resume2")}
                    } else {
                        {t("scheduled.schedulesPage.pause2")}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{ScheduleRule, SessionModel};

    #[test]
    fn routines_have_their_paths_and_keep_only_name_prompt_and_rule() {
        assert_eq!(routines_path("b 1"), "/api/bots/b%201/routines");
        assert_eq!(toggle_path("s1", true), "/api/schedules/s1/resume");
        assert_eq!(toggle_path("s1", false), "/api/schedules/s1/pause");
        let routine = routine_of(CreateScheduleRequest {
            name: "Notes".into(),
            prompt: "Sum up".into(),
            rule: ScheduleRule::Daily { hour: 9, minute: 0 },
            model: SessionModel {
                provider: String::new(),
                model: String::new(),
                effort: Default::default(),
            },
            folder_id: None,
            target: None,
        });
        assert_eq!(routine.name, "Notes");
        assert_eq!(routine.rule, ScheduleRule::Daily { hour: 9, minute: 0 });
    }
}
