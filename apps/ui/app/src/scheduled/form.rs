//! A schedule's name, prompt, repeat rule, model and chat folder.

use dioxus::prelude::*;
use protocol::types::{
    ChatFolder, CreateScheduleRequest, ModelCatalog, Schedule, ScheduleTarget, SessionModel,
};

use super::{RuleFields, RuleKind, Unit, weekdays};
use crate::i18n::{t, tf, tn};
use crate::settings::models::ModelFields;
use crate::settings::{Failure, INPUT, OUTLINE, PRIMARY, SELECT};

const FIELD: &str = "flex flex-col gap-1 text-sm";
const NARROW: &str = "h-9 w-28 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const MONO: &str = "h-9 w-full rounded-md border border-input bg-transparent px-3 font-mono text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const AREA: &str = "min-h-24 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const HINT: &str = "text-xs text-muted-foreground";
// i18n: not translatable (the protocol's name for an existing-session target).
const SESSION: &str = "session";

/// The form for a new schedule, or for `initial` when it edits one. It
/// hands back the request a create would send; `folder_id` `None` means no
/// folder, so an edit can take a schedule out of one. A bot's routine
/// (#523) asks only for the name, prompt and repeat rule, because it runs
/// with the bot's model in the bot's chat.
#[component]
pub fn ScheduleForm(
    catalog: ModelCatalog,
    folders: Vec<ChatFolder>,
    initial: Option<Schedule>,
    saving: bool,
    error: Option<String>,
    onsubmit: EventHandler<CreateScheduleRequest>,
    oncancel: EventHandler<()>,
    #[props(default)] for_bot: bool,
) -> Element {
    let start = initial.clone();
    let mut name = use_signal(|| start.as_ref().map(|s| s.name.clone()).unwrap_or_default());
    let mut prompt = use_signal(|| start.as_ref().map(|s| s.prompt.clone()).unwrap_or_default());
    let mut rule = use_signal(|| RuleFields::of(start.as_ref().map(|s| &s.rule)));
    let default_model = catalog.default.clone();
    let mut model = use_signal(|| start.as_ref().map(|s| s.model.clone()).or(default_model));
    let mut folder = use_signal(|| {
        start
            .as_ref()
            .and_then(|s| s.folder_id.clone())
            .unwrap_or_default()
    });

    let mut target = use_signal(|| {
        start
            .as_ref()
            .map(|s| s.target.kind().to_owned())
            .unwrap_or_else(|| "new".to_owned())
    });
    let mut session = use_signal(|| match start.as_ref().map(|s| &s.target) {
        Some(ScheduleTarget::Session { session_id }) => session_id.clone(),
        _ => String::new(),
    });

    let built = rule.read().rule();
    let picked = chosen_target(&target.read(), &session.read());
    let picked_session = target.read().as_str() == SESSION;
    let ready = !name.read().trim().is_empty()
        && (for_bot || picked.is_some())
        && !prompt.read().trim().is_empty()
        && (for_bot || model.read().is_some())
        && built.is_some();
    let submit = move |event: FormEvent| {
        event.prevent_default();
        let Some(rule) = rule.read().rule() else {
            return;
        };
        // A bot's routine runs with the bot's own model; the host sets it.
        let unset = || SessionModel {
            provider: String::new(),
            model: String::new(),
            effort: Default::default(),
        };
        let Some(model) = model().or_else(|| for_bot.then(unset)) else {
            return;
        };
        if !ready {
            return;
        }
        let chosen = folder();
        let delivery = chosen_target(&target.read(), &session.read());
        onsubmit.call(CreateScheduleRequest {
            name: name.read().trim().to_owned(),
            prompt: prompt.read().trim().to_owned(),
            rule,
            model,
            folder_id: (!chosen.is_empty()).then_some(chosen),
            target: delivery,
        });
    };

    let label = match &initial {
        Some(s) => tf("scheduled.scheduleForm.edit", &[("name", &s.name)]),
        None => t("scheduled.scheduleForm.newSchedule"),
    };
    let fields = rule();
    let kind = fields.kind;
    let current_folder = folder();
    let folder_gone = !current_folder.is_empty() && !folders.iter().any(|f| f.id == current_folder);
    let show_folders = !folders.is_empty() || !current_folder.is_empty();
    let days = weekdays();

    rsx! {
        form {
            "aria-label": "{label}",
            class: "flex flex-col gap-3 rounded-lg border p-4",
            onsubmit: submit,
            label { class: FIELD,
                {t("common.name")}
                input {
                    class: INPUT,
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                }
            }
            label { class: FIELD,
                {t("scheduled.scheduleForm.prompt")}
                textarea {
                    class: AREA,
                    rows: 4,
                    value: "{prompt}",
                    oninput: move |e| prompt.set(e.value()),
                }
            }
            div { class: "flex flex-wrap items-end gap-3",
                label { class: FIELD,
                    {t("scheduled.scheduleForm.repeat")}
                    select {
                        class: SELECT,
                        value: kind.value(),
                        onchange: move |e| {
                            if let Some(next) = RuleKind::parse(&e.value()) {
                                rule.write().kind = next;
                            }
                        },
                        for option in RuleKind::ALL {
                            option { key: "{option.value()}", value: option.value(), {option.label()} }
                        }
                    }
                }
                if matches!(kind, RuleKind::After | RuleKind::Every) {
                    label { class: FIELD,
                        if kind == RuleKind::After {
                            {t("scheduled.scheduleForm.delay")}
                        } else {
                            {t("scheduled.scheduleForm.interval")}
                        }
                        input {
                            class: NARROW,
                            r#type: "number",
                            min: 1,
                            value: "{fields.amount}",
                            oninput: move |e| {
                                rule.write().amount = e.value().trim().parse::<u32>().unwrap_or(0);
                            },
                        }
                    }
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.unit")}
                        select {
                            class: SELECT,
                            value: fields.unit.value(),
                            onchange: move |e| {
                                if let Some(unit) = Unit::parse(&e.value()) {
                                    rule.write().unit = unit;
                                }
                            },
                            for unit in Unit::ALL {
                                option { key: "{unit.value()}", value: unit.value(),
                                    {tn(unit.key(), 2, &[])}
                                }
                            }
                        }
                    }
                }
                if kind == RuleKind::At {
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.dateAndTime")}
                        input {
                            class: INPUT,
                            r#type: "datetime-local",
                            value: "{fields.at}",
                            oninput: move |e| rule.write().at = e.value(),
                        }
                    }
                }
                if kind == RuleKind::Weekly {
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.day")}
                        select {
                            class: SELECT,
                            value: "{fields.weekday}",
                            onchange: move |e| {
                                if let Ok(day) = e.value().parse::<u8>() {
                                    rule.write().weekday = day.min(6);
                                }
                            },
                            for (i , day) in days.iter().enumerate() {
                                option { key: "{i}", value: "{i}", "{day}" }
                            }
                        }
                    }
                }
                if matches!(kind, RuleKind::Daily | RuleKind::Weekly) {
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.time")}
                        input {
                            class: NARROW,
                            r#type: "time",
                            value: "{fields.time}",
                            oninput: move |e| rule.write().time = e.value(),
                        }
                    }
                }
                if kind == RuleKind::Rrule {
                    label { class: "flex min-w-60 flex-1 flex-col gap-1 text-sm",
                        {t("scheduled.scheduleForm.recurrenceRule")}
                        input {
                            class: MONO,
                            // i18n: not translatable (an iCalendar rule).
                            placeholder: "FREQ=WEEKLY;BYDAY=MO,WE",
                            value: "{fields.rrule}",
                            oninput: move |e| rule.write().rrule = e.value(),
                        }
                    }
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.starts")}
                        input {
                            class: INPUT,
                            r#type: "datetime-local",
                            value: "{fields.start}",
                            oninput: move |e| rule.write().start = e.value(),
                        }
                    }
                }
                if kind == RuleKind::Cron {
                    label { class: "flex min-w-60 flex-1 flex-col gap-1 text-sm",
                        {t("scheduled.scheduleForm.cronExpression")}
                        input {
                            class: MONO,
                            placeholder: "*/30 * * * *",
                            value: "{fields.cron}",
                            oninput: move |e| rule.write().cron = e.value(),
                        }
                    }
                }
            }
            if kind == RuleKind::Cron {
                p { class: HINT, {t("scheduled.scheduleForm.fiveFieldsMinuteHourDay")} }
            }
            if kind == RuleKind::Rrule {
                p { class: HINT, {t("scheduled.scheduleForm.recurrenceHint")} }
            }
            if kind == RuleKind::Every {
                p { class: HINT, {t("scheduled.scheduleForm.intervalHint")} }
            }
            if let Some(value) = model().filter(|_| !for_bot) {
                div { class: "flex flex-col gap-1.5 text-sm",
                    span { {t("common.model")} }
                    ModelFields {
                        catalog: catalog.clone(),
                        value,
                        onchange: move |m| model.set(Some(m)),
                    }
                }
            }
            if show_folders && !for_bot {
                label { class: FIELD,
                    {t("scheduled.scheduleForm.chatFolder")}
                    select {
                        class: SELECT,
                        value: "{current_folder}",
                        onchange: move |e| folder.set(e.value()),
                        option { value: "", {t("scheduled.scheduleForm.noFolder")} }
                        for f in folders.iter() {
                            option { key: "{f.id}", value: "{f.id}", "{f.name}" }
                        }
                        if folder_gone {
                            option { value: "{current_folder}", {t("scheduled.scheduleForm.aDeletedFolder")} }
                        }
                    }
                }
            }
            div { class: "flex flex-wrap items-end gap-3", hidden: for_bot,
                label { class: FIELD,
                    {t("scheduled.scheduleForm.deliverInto")}
                    select {
                        class: SELECT,
                        value: "{target}",
                        onchange: move |e| target.set(e.value()),
                        option { value: "new", {t("scheduled.target.new")} }
                        option { value: "new_once", {t("scheduled.target.newOnce")} }
                        option { value: "session", {t("scheduled.target.session")} }
                    }
                }
                if picked_session {
                    label { class: FIELD,
                        {t("scheduled.scheduleForm.sessionId")}
                        input {
                            class: MONO,
                            value: "{session}",
                            oninput: move |e| session.set(e.value()),
                        }
                    }
                }
            }
            Failure { text: error }
            div { class: "flex gap-2",
                button {
                    r#type: "submit",
                    class: PRIMARY,
                    disabled: saving || !ready,
                    if initial.is_some() {
                        {t("common.save")}
                    } else {
                        {t("scheduled.scheduleForm.createSchedule")}
                    }
                }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    onclick: move |_| oncancel.call(()),
                    {t("common.cancel")}
                }
            }
        }
    }
}

/// The delivery target the picker names, or `None` while "an existing
/// session" has no session id yet.
fn chosen_target(kind: &str, session: &str) -> Option<ScheduleTarget> {
    match kind {
        "new_once" => Some(ScheduleTarget::NewOnce),
        SESSION => {
            let id = session.trim();
            (!id.is_empty()).then(|| ScheduleTarget::Session {
                session_id: id.to_owned(),
            })
        }
        _ => Some(ScheduleTarget::New),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn Blank() -> Element {
        rsx! {
            ScheduleForm {
                catalog: ModelCatalog { providers: Vec::new(), default: None },
                folders: Vec::new(),
                initial: None,
                saving: false,
                error: None,
                onsubmit: |_| {},
                oncancel: |_| {},
            }
        }
    }

    #[test]
    fn the_form_offers_every_timing_kind_and_target() {
        let mut dom = VirtualDom::new(Blank);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(RuleKind::ALL.len(), 7);
        for kind in RuleKind::ALL {
            assert!(html.contains(&kind.label()), "{}", kind.value());
        }
        for target in [
            "scheduled.target.new",
            "scheduled.target.newOnce",
            "scheduled.target.session",
        ] {
            assert!(html.contains(&t(target)), "{target}");
        }
    }

    #[test]
    fn an_existing_session_needs_its_id() {
        assert_eq!(chosen_target("session", " "), None);
        assert_eq!(
            chosen_target("session", "abc"),
            Some(ScheduleTarget::Session {
                session_id: "abc".into()
            })
        );
        assert_eq!(chosen_target("new_once", ""), Some(ScheduleTarget::NewOnce));
        assert_eq!(chosen_target("new", ""), Some(ScheduleTarget::New));
    }
}
