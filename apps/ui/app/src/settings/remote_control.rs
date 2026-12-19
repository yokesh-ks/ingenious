//! Remote Control (PRD 2.0 §15 Settings → Remote Control, §17): what each
//! paired device may do on this host, whether its changes wait for an
//! answer here, the changes waiting now, and a record of what devices did.

use std::time::Duration;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    ApprovalAnswer, DeviceAccess, DeviceInfo, RemoteApproval, RemoteAuditEntry, RemoteCapability,
    RemoteControlStatus, RemotePolicy,
};
use transport::{Connector, DefaultConnector};

use super::{Failure, Load, OUTLINE, PRIMARY, SELECT, Toggle, use_load};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::shell::encode;

/// How often the page and the header's indicator look for waiting changes.
pub const POLL: Duration = Duration::from_secs(3);

/// The catalogue keys of a capability's name and what it lets a device do.
pub fn capability_keys(capability: RemoteCapability) -> (&'static str, &'static str) {
    match capability {
        RemoteCapability::Chat => (
            "settings.remote.capability.chat",
            "settings.remote.capability.chatHint",
        ),
        RemoteCapability::WorkbenchView => (
            "settings.remote.capability.workbenchView",
            "settings.remote.capability.workbenchViewHint",
        ),
        RemoteCapability::WorkbenchControl => (
            "settings.remote.capability.workbenchControl",
            "settings.remote.capability.workbenchControlHint",
        ),
        RemoteCapability::Terminal => (
            "settings.remote.capability.terminal",
            "settings.remote.capability.terminalHint",
        ),
        RemoteCapability::FileOperations => (
            "settings.remote.capability.fileOperations",
            "settings.remote.capability.fileOperationsHint",
        ),
        RemoteCapability::BotApprovals => (
            "settings.remote.capability.botApprovals",
            "settings.remote.capability.botApprovalsHint",
        ),
        RemoteCapability::Usage => (
            "settings.remote.capability.usage",
            "settings.remote.capability.usageHint",
        ),
    }
}

/// The access a device has with one capability turned on or off.
pub fn with_capability(
    device: &DeviceInfo,
    capability: RemoteCapability,
    on: bool,
) -> DeviceAccess {
    let capabilities = RemoteCapability::ALL
        .into_iter()
        .filter(|c| {
            if *c == capability {
                on
            } else {
                device.capabilities.contains(c)
            }
        })
        .collect();
    DeviceAccess {
        capabilities,
        policy: device.policy,
    }
}

/// Reads the page again every [`POLL`], so a waiting change shows up.
fn use_poll(mut again: Signal<u32>) {
    let _poll = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            again += 1;
        }
    });
}

#[component]
pub fn RemoteControlSection() -> Element {
    let (load, again) = use_load::<RemoteControlStatus>("/api/remote-control");
    use_poll(again);
    let failure = use_signal(|| None::<String>);
    let status = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.remote.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(status) => status,
    };
    let devices: Vec<DeviceInfo> = status
        .devices
        .iter()
        .filter(|d| d.revoked_at.is_none())
        .cloned()
        .collect();
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.remote.intro")} }
        p { class: "text-sm", aria_live: "polite",
            {tn("settings.remote.active", i64::from(status.active), &[])}
        }
        Failure { text: failure() }
        if !status.pending.is_empty() {
            section {
                aria_label: t("settings.remote.pendingTitle"),
                class: "flex flex-col gap-2 rounded-lg border border-primary/40 p-4",
                h3 { class: "text-sm font-semibold", {t("settings.remote.pendingTitle")} }
                ul { class: "flex flex-col divide-y",
                    for approval in status.pending.clone() {
                        PendingRow { key: "{approval.id}", approval, failure, again }
                    }
                }
            }
        }
        if devices.is_empty() {
            section { class: "flex flex-col gap-2 rounded-lg border border-dashed p-4",
                p { class: "text-sm", {t("settings.remote.noDevices")} }
                Link {
                    to: Route::Settings { section: "pairing".into() },
                    class: "text-sm text-primary hover:underline",
                    {t("settings.remote.pairLink")}
                }
            }
        }
        for device in devices {
            DeviceAccessCard { key: "{device.id}", device, failure, again }
        }
        AuditCard { audit: status.audit.clone() }
    }
}

/// A change a device asked for, with Allow and Deny.
#[component]
fn PendingRow(
    approval: RemoteApproval,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let answer = move |approve: bool| {
        let host = host.clone();
        let id = approval.id.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            let path = format!("/api/remote-control/approvals/{}", encode(&id));
            match host.post(&path, &ApprovalAnswer { approve }).await {
                Ok(()) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let allow = answer.clone();
    let what = format!("{} {}", approval.method, approval.path);
    rsx! {
        li { class: "flex items-center justify-between gap-3 py-2",
            div { class: "min-w-0",
                p { class: "text-sm",
                    {tf("settings.remote.pendingAsks", &[("device", &approval.device_name)])}
                }
                code { class: "block truncate text-xs text-muted-foreground", "{what}" }
                p { class: "text-xs text-muted-foreground",
                    {tf("settings.remote.pendingExpires", &[("when", &relative(approval.expires_at))])}
                }
            }
            div { class: "flex shrink-0 gap-2",
                button {
                    r#type: "button",
                    class: PRIMARY,
                    aria_label: tf("settings.remote.allowAria", &[("device", &approval.device_name)]),
                    onclick: move |_| allow(true),
                    {t("settings.remote.allow")}
                }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    aria_label: tf("settings.remote.denyAria", &[("device", &approval.device_name)]),
                    onclick: move |_| answer(false),
                    {t("settings.remote.deny")}
                }
            }
        }
    }
}

/// One device's capabilities and approval policy.
#[component]
fn DeviceAccessCard(
    device: DeviceInfo,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let id = device.id.clone();
    let save = move |access: DeviceAccess| {
        let host = host.clone();
        let id = id.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            let path = format!("/api/devices/{}/access", encode(&id));
            match host.put::<_, DeviceInfo>(&path, &access).await {
                Ok(_) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let set_policy = save.clone();
    // i18n: not translatable (form values).
    let policy = match device.policy {
        RemotePolicy::AskForChanges => "ask",
        RemotePolicy::AlwaysAllow => "allow",
    };
    rsx! {
        section {
            aria_label: device.name.clone(),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-center gap-2",
                Icon { icon: IconType::Smartphone, class: "size-4 text-muted-foreground" }
                h3 { class: "text-sm font-semibold", "{device.name}" }
            }
            ul { class: "flex flex-col divide-y",
                for capability in RemoteCapability::ALL {
                    li { class: "flex items-center justify-between gap-3 py-2",
                        div { class: "min-w-0",
                            p { class: "text-sm", {t(capability_keys(capability).0)} }
                            p { class: "text-xs text-muted-foreground", {t(capability_keys(capability).1)} }
                        }
                        Toggle {
                            checked: device.capabilities.contains(&capability),
                            label: tf(
                                "settings.remote.capabilityAria",
                                &[("capability", &t(capability_keys(capability).0)), ("device", &device.name)],
                            ),
                            onchange: {
                                let save = save.clone();
                                let device = device.clone();
                                move |on| save(with_capability(&device, capability, on))
                            },
                        }
                    }
                }
            }
            label { class: "flex flex-col gap-1",
                span { class: "text-sm font-medium", {t("settings.remote.policy")} }
                select {
                    class: SELECT,
                    value: "{policy}",
                    onchange: {
                        let device = device.clone();
                        move |e: FormEvent| {
                            let policy = if e.value() == "allow" {
                                RemotePolicy::AlwaysAllow
                            } else {
                                RemotePolicy::AskForChanges
                            };
                            set_policy(DeviceAccess { capabilities: device.capabilities.clone(), policy });
                        }
                    },
                    option { value: "ask", selected: policy == "ask", {t("settings.remote.policyAsk")} }
                    option { value: "allow", selected: policy == "allow", {t("settings.remote.policyAllow")} }
                }
                span { class: "text-xs text-muted-foreground",
                    if device.policy == RemotePolicy::AskForChanges {
                        {t("settings.remote.policyAskHint")}
                    } else {
                        {t("settings.remote.policyAllowHint")}
                    }
                }
            }
        }
    }
}

/// What devices did lately, newest first.
#[component]
fn AuditCard(audit: Vec<RemoteAuditEntry>) -> Element {
    rsx! {
        section {
            aria_label: t("settings.remote.auditTitle"),
            class: "flex flex-col gap-2 rounded-lg border p-4",
            h3 { class: "text-sm font-semibold", {t("settings.remote.auditTitle")} }
            if audit.is_empty() {
                p { class: "text-xs text-muted-foreground", {t("settings.remote.auditEmpty")} }
            } else {
                ul { class: "flex flex-col divide-y",
                    for (index, entry) in audit.into_iter().enumerate() {
                        AuditRow { key: "{index}", entry }
                    }
                }
            }
        }
    }
}

#[component]
fn AuditRow(entry: RemoteAuditEntry) -> Element {
    let refused = entry.status == 403;
    let who = if entry.device_name.is_empty() {
        t("settings.remote.unknownDevice")
    } else {
        entry.device_name.clone()
    };
    let what = format!("{} {}", entry.method, entry.path);
    rsx! {
        li { class: "flex items-center justify-between gap-3 py-1.5",
            div { class: "min-w-0",
                p { class: "text-xs",
                    span { class: "font-medium", "{who}" }
                    " · "
                    {relative(entry.at)}
                }
                code { class: "block truncate text-xs text-muted-foreground", "{what}" }
            }
            span {
                class: "shrink-0 text-xs",
                class: if refused { "text-destructive" } else { "text-muted-foreground" },
                if refused {
                    {t("settings.remote.refused")}
                } else {
                    {t("settings.remote.done")}
                }
            }
        }
    }
}

/// The header's sign that devices are connected or waiting on an answer.
/// Shows nothing when neither, or when this client may not see it.
#[component]
pub fn RemoteIndicator() -> Element {
    let (load, again) = use_load::<RemoteControlStatus>("/api/remote-control");
    use_poll(again);
    let Some(status) = load.read().ready().cloned() else {
        return rsx! {};
    };
    let waiting = status.pending.len();
    if status.active == 0 && waiting == 0 {
        return rsx! {};
    }
    let text = if waiting > 0 {
        tn(
            "settings.remote.indicatorWaiting",
            i64::try_from(waiting).unwrap_or(i64::MAX),
            &[],
        )
    } else {
        tn(
            "settings.remote.indicatorActive",
            i64::from(status.active),
            &[],
        )
    };
    rsx! {
        Link {
            to: Route::Settings { section: "remote-control".into() },
            title: text.clone(),
            class: if waiting > 0 { "inline-flex h-7 items-center gap-1.5 rounded-md bg-primary px-2 text-xs font-medium text-primary-foreground" } else { "inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-muted-foreground hover:bg-accent" },
            Icon { icon: IconType::MonitorSmartphone, class: "size-4" }
            span { "{text}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::NoOpMutations;

    fn render(view: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    fn device(capabilities: Vec<RemoteCapability>, policy: RemotePolicy) -> DeviceInfo {
        DeviceInfo {
            id: "d1".into(),
            name: "Ana's phone".into(),
            platform: "android".into(),
            created_at: 1,
            last_seen: None,
            revoked_at: None,
            capabilities,
            policy,
        }
    }

    #[test]
    fn turning_a_capability_on_or_off_keeps_the_others() {
        let d = device(vec![RemoteCapability::Chat], RemotePolicy::AlwaysAllow);
        let on = with_capability(&d, RemoteCapability::Usage, true);
        assert_eq!(
            on.capabilities,
            vec![RemoteCapability::Chat, RemoteCapability::Usage]
        );
        assert_eq!(on.policy, RemotePolicy::AlwaysAllow);
        let off = with_capability(&d, RemoteCapability::Chat, false);
        assert!(off.capabilities.is_empty());
    }

    #[test]
    fn every_capability_has_a_name_and_a_hint() {
        for c in RemoteCapability::ALL {
            let (name, hint) = capability_keys(c);
            assert_ne!(t(name), name);
            assert_ne!(t(hint), hint);
        }
    }

    #[test]
    fn a_device_card_shows_each_capability_off_and_asks_for_changes() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            rsx! {
                DeviceAccessCard {
                    device: device(vec![], RemotePolicy::AskForChanges),
                    failure,
                    again,
                }
            }
        }
        let html = render(view);
        assert_eq!(html.matches("role=\"switch\"").count(), 7, "{html}");
        assert!(
            !html.contains("aria-checked=\"true\""),
            "all off for a new device"
        );
        assert!(html.contains(&t("settings.remote.policyAskHint")));
    }

    #[test]
    fn a_waiting_change_names_the_device_and_what_it_asks() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            let approval = RemoteApproval {
                id: "a1".into(),
                device_id: "d1".into(),
                device_name: "Ana's phone".into(),
                method: "POST".into(),
                path: "/api/sessions/s1/push".into(),
                requested_at: 0,
                expires_at: i64::MAX / 2,
            };
            rsx! { PendingRow { approval, failure, again } }
        }
        let html = render(view);
        assert!(html.contains("POST /api/sessions/s1/push"), "{html}");
        assert!(html.contains(&t("settings.remote.allow")));
        assert!(html.contains(&t("settings.remote.deny")));
    }

    #[test]
    fn the_audit_marks_refusals() {
        fn view() -> Element {
            let audit = vec![
                RemoteAuditEntry {
                    device_id: "d1".into(),
                    device_name: "Ana's phone".into(),
                    method: "POST".into(),
                    path: "/api/x".into(),
                    status: 403,
                    at: 0,
                },
                RemoteAuditEntry {
                    device_id: "gone".into(),
                    device_name: String::new(),
                    method: "PUT".into(),
                    path: "/api/y".into(),
                    status: 200,
                    at: 0,
                },
            ];
            rsx! { AuditCard { audit } }
        }
        let html = render(view);
        assert!(html.contains(&t("settings.remote.refused")), "{html}");
        assert!(html.contains(&t("settings.remote.unknownDevice")));
    }
}
