//! The Security Bot section (PRD 2.0 §13, #552, #553): each repository's
//! bot opens from here, and the plan is chosen here. On Free and Starter
//! an upgrade banner shows and the bot cannot be opened or asked.

use dioxus::prelude::*;
use protocol::types::{AskSecurityBot, Bot, Project, SecurityBotAccess, SetSecurityPlan};

use super::NOTE;
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::settings::{Failure, Load, OUTLINE, SELECT, use_load};

// i18n: not translatable (host paths).
pub const ACCESS: &str = "/api/security/bot";
// i18n: not translatable (host paths).
const PLAN: &str = "/api/security/plan";
// i18n: not translatable (host paths).
const REPOSITORIES: &str = "/api/repositories";

/// The label key of a plan the host knows.
pub fn plan_key(plan: &str) -> &'static str {
    match plan {
        // i18n: not translatable (plans the host knows)
        "starter" => "security.plan.starter",
        "pro" => "security.plan.pro",
        "team" => "security.plan.team",
        "enterprise" => "security.plan.enterprise",
        _ => "security.plan.free",
    }
}

/// Whether bot `id` is a Security Bot that the plan keeps locked.
pub fn locked_bot(access: &SecurityBotAccess, id: &str) -> bool {
    !access.unlocked && access.bots.iter().any(|b| b.bot_id == id)
}

/// The banner Free and Starter see.
#[component]
pub fn UpgradeBanner() -> Element {
    rsx! {
        div { role: "status", class: "flex flex-col gap-1 rounded-md border border-amber-500/40 bg-amber-500/10 p-3 text-sm",
            p { class: "font-medium", {t("security.plan.bannerTitle")} }
            p { class: NOTE, {t("security.plan.banner")} }
        }
    }
}

#[component]
pub fn SecurityBotSection() -> Element {
    let host = use_host();
    let (access, mut again) = use_load::<SecurityBotAccess>(ACCESS);
    let (projects, _) = use_load::<Vec<Project>>(REPOSITORIES);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let plan_host = host.clone();
    let choose_plan = move |plan: String| {
        let host = plan_host.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host
                .put::<_, SecurityBotAccess>(PLAN, &SetSecurityPlan { plan })
                .await
            {
                Ok(_) => again += 1,
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let open = move |repo: String| {
        let host = host.clone();
        let body = AskSecurityBot {
            repo: Some(repo),
            finding_id: None,
        };
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.post::<_, Bot>(ACCESS, &body).await {
                Ok(bot) => {
                    navigator().push(Route::BotChat { id: bot.id });
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let known: Vec<Project> = match projects() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        match access() {
            Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(seen) => rsx! {
                label { class: "flex max-w-xs flex-col gap-1 text-sm",
                    {t("security.plan.label")}
                    select {
                        class: SELECT,
                        disabled: busy(),
                        value: "{seen.plan}",
                        onchange: move |e| choose_plan(e.value()),
                        for plan in seen.plans.clone() {
                            option { key: "{plan}", value: "{plan}", selected: plan == seen.plan, {t(plan_key(&plan))} }
                        }
                    }
                }
                p { class: NOTE, {t("security.plan.about")} }
                if !seen.unlocked {
                    UpgradeBanner {}
                }
                if known.is_empty() {
                    p { class: NOTE, {t("security.bot.noRepositories")} }
                } else {
                    ul { "aria-label": t("security.section.securityBot"), class: "flex flex-col divide-y rounded-md border",
                        for project in known {
                            li { key: "{project.id}", class: "flex items-center justify-between gap-3 px-3 py-2 text-sm",
                                span { class: "min-w-0 truncate", title: "{project.path}", {project.name.clone()} }
                                button {
                                    class: OUTLINE,
                                    r#type: "button",
                                    disabled: busy() || !seen.unlocked,
                                    onclick: {
                                        let repo = project.path.clone();
                                        let open = open.clone();
                                        move |_| open(repo.clone())
                                    },
                                    {t("security.bot.open")}
                                }
                            }
                        }
                    }
                }
            },
        }
        Failure { text: error() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::SecurityBotEntry;

    #[test]
    fn only_a_locked_plan_locks_a_security_bot() {
        let mut access = SecurityBotAccess {
            plan: "free".into(),
            unlocked: false,
            plans: vec![],
            bots: vec![SecurityBotEntry {
                repo: "/r".into(),
                bot_id: "b1".into(),
            }],
        };
        assert!(locked_bot(&access, "b1"));
        assert!(!locked_bot(&access, "other"));
        access.unlocked = true;
        assert!(!locked_bot(&access, "b1"));
        assert_eq!(plan_key("pro"), "security.plan.pro");
        assert_eq!(plan_key("unknown"), "security.plan.free");
    }
}
