//! Pairing another device with this host (PRD 2.0 §15 Settings → Pairing):
//! a QR code and a link that carry a one-time code, how long the code still
//! works, a button for a new one, the switch that lets devices on the local
//! network reach the host, and where the host can be reached.

use std::time::Duration;

use dioxus::prelude::*;
use protocol::types::{NetworkAccess, NetworkRequest, PairingStatus};
use transport::{Connector, DefaultConnector};

use super::{Failure, GHOST, Load, OUTLINE, PRIMARY, Toggle, use_load};
use crate::host::use_host;
use crate::i18n::{now_millis, relative, t, tf, tn};
use crate::messages::host_error;
use crate::views::copy_button::CopyButton;

/// How often the time left on the code is redrawn.
const TICK: Duration = Duration::from_secs(1);

/// The dark squares of `text` as a QR code: the number of squares on a
/// side and one SVG path that draws them, a unit square each.
pub fn qr_path(text: &str) -> Option<(usize, String)> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let width = code.width();
    let mut path = String::new();
    for (index, color) in code.to_colors().into_iter().enumerate() {
        if color == qrcode::Color::Dark {
            let (x, y) = (index % width, index / width);
            path.push_str(&format!("M{x} {y}h1v1h-1z"));
        }
    }
    Some((width, path))
}

/// Whether the code in the link no longer works.
pub fn expired(status: &PairingStatus, now: i64) -> bool {
    status.expires_at <= now
}

#[component]
pub fn PairingSection() -> Element {
    let (load, again) = use_load::<PairingStatus>("/api/pairing");
    let failure = use_signal(|| None::<String>);
    // Redraws the time left every second.
    let mut now = use_signal(now_millis);
    let _tick = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(TICK).await;
            now.set(now_millis());
        }
    });
    let status = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.pairing.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(status) => status,
    };
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.pairing.intro")} }
        Failure { text: failure() }
        PairingCode { status: status.clone(), now: now(), failure, again }
        NetworkAccessCard { status, failure, again }
    }
}

/// The QR code, the link and how long they still work.
#[component]
fn PairingCode(
    status: PairingStatus,
    now: i64,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let gone = expired(&status, now);
    let refresh = move |_| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        spawn(async move {
            match host.post_for::<PairingStatus>("/api/pairing/refresh").await {
                Ok(_) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let qr = qr_path(&status.link);
    rsx! {
        section {
            aria_label: t("settings.pairing.codeTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-start",
            if let Some((width, path)) = qr {
                svg {
                    role: "img",
                    "aria-label": t("settings.pairing.qrAria"),
                    view_box: "-2 -2 {width + 4} {width + 4}",
                    class: "size-40 shrink-0 rounded-md bg-white",
                    class: if gone { "opacity-30" },
                    path { d: "{path}", fill: "black" }
                }
            }
            div { class: "flex min-w-0 flex-1 flex-col gap-2",
                h3 { class: "text-sm font-semibold", {t("settings.pairing.codeTitle")} }
                p { class: "text-xs text-muted-foreground", {t("settings.pairing.codeHint")} }
                div { class: "flex items-center gap-2",
                    code { class: "min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 text-xs", "{status.link}" }
                    CopyButton { text: status.link.clone(), label: t("settings.pairing.copyLink") }
                }
                p {
                    class: "text-xs",
                    class: if gone { "text-destructive" } else { "text-muted-foreground" },
                    aria_live: "polite",
                    if gone {
                        {t("settings.pairing.expired")}
                    } else {
                        {tf("settings.pairing.expiresIn", &[("when", &relative(status.expires_at))])}
                    }
                }
                div {
                    button { r#type: "button", class: if gone { PRIMARY } else { OUTLINE }, onclick: refresh,
                        {t("settings.pairing.refresh")}
                    }
                }
            }
        }
    }
}

/// The switch between this machine only and the local network, with a
/// confirmation before other devices can reach the host.
#[component]
fn NetworkAccessCard(
    status: PairingStatus,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let lan = status.network == NetworkAccess::Lan;
    let set = move |network: NetworkAccess| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        failure.set(None);
        confirming.set(false);
        spawn(async move {
            match host
                .put::<_, PairingStatus>("/api/pairing/network", &NetworkRequest { network })
                .await
            {
                Ok(_) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let mut on_toggle = set.clone();
    rsx! {
        section {
            aria_label: t("settings.pairing.networkTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-start justify-between gap-3",
                div {
                    h3 { class: "text-sm font-semibold", {t("settings.pairing.networkTitle")} }
                    p { class: "text-xs text-muted-foreground",
                        if lan {
                            {t("settings.pairing.lanOn")}
                        } else {
                            {t("settings.pairing.loopbackOn")}
                        }
                    }
                }
                Toggle {
                    checked: lan,
                    label: t("settings.pairing.networkSwitch"),
                    onchange: move |on: bool| {
                        if on {
                            confirming.set(true);
                        } else {
                            on_toggle(NetworkAccess::Loopback);
                        }
                    },
                }
            }
            if confirming() {
                div {
                    role: "alertdialog",
                    aria_label: t("settings.pairing.confirmTitle"),
                    class: "flex flex-col gap-2 rounded-md border border-destructive/40 bg-destructive/5 p-3",
                    p { class: "text-sm font-medium", {t("settings.pairing.confirmTitle")} }
                    p { class: "text-xs text-muted-foreground", {t("settings.pairing.confirmHint")} }
                    div { class: "flex gap-2",
                        button {
                            r#type: "button",
                            class: PRIMARY,
                            onclick: {
                                let mut set = set.clone();
                                move |_| set(NetworkAccess::Lan)
                            },
                            {t("settings.pairing.confirmLan")}
                        }
                        button { r#type: "button", class: GHOST, onclick: move |_| confirming.set(false),
                            {t("common.cancel")}
                        }
                    }
                }
            }
            div { class: "flex flex-col gap-1",
                h4 { class: "text-xs font-medium", {t("settings.pairing.serverTitle")} }
                ul { aria_label: t("settings.pairing.addresses"), class: "flex flex-col gap-1",
                    for address in status.addresses.iter() {
                        li { key: "{address}", class: "text-xs",
                            code { "{address}" }
                        }
                    }
                }
                p { class: "text-xs text-muted-foreground",
                    {tn("settings.pairing.devices", status.devices as i64, &[])}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(network: NetworkAccess, expires_at: i64) -> PairingStatus {
        PairingStatus {
            link: "http://127.0.0.1:3000/pair?code=abc".into(),
            expires_at,
            network,
            addresses: vec!["http://127.0.0.1:3000".into()],
            devices: 2,
        }
    }

    #[test]
    fn the_link_draws_as_a_qr_code() {
        let (width, path) = qr_path("http://127.0.0.1:3000/pair?code=abc").unwrap();
        assert!(width >= 21, "a QR code is at least 21 squares across");
        assert!(
            path.starts_with("M0 0h1v1h-1z"),
            "the top-left finder is dark"
        );
    }

    #[test]
    fn a_code_is_expired_from_its_expiry_time() {
        let s = status(NetworkAccess::Loopback, 1_000);
        assert!(!expired(&s, 999));
        assert!(expired(&s, 1_000));
    }

    fn render(view: fn() -> Element) -> String {
        use dioxus::core::NoOpMutations;
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_code_card_shows_the_qr_code_link_and_refresh() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            use_hook(|| provide_context(platform::fake::FakePlatform::new().platform()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            rsx! { PairingCode { status: status(NetworkAccess::Loopback, i64::MAX), now: 0, failure, again } }
        }
        let html = render(view);
        assert!(html.contains("<svg"), "{html}");
        assert!(html.contains("pair?code=abc"));
        assert!(html.contains(&t("settings.pairing.refresh")));
        assert!(!html.contains(&t("settings.pairing.expired")));
    }

    #[test]
    fn an_expired_code_says_so() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            use_hook(|| provide_context(platform::fake::FakePlatform::new().platform()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            rsx! { PairingCode { status: status(NetworkAccess::Loopback, 10), now: 20, failure, again } }
        }
        assert!(render(view).contains(&t("settings.pairing.expired")));
    }

    #[test]
    fn the_network_card_shows_where_the_host_listens() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None);
            let again = use_signal(|| 0);
            rsx! { NetworkAccessCard { status: status(NetworkAccess::Loopback, 10), failure, again } }
        }
        let html = render(view);
        assert!(html.contains(&t("settings.pairing.loopbackOn")));
        assert!(html.contains("http://127.0.0.1:3000"));
        assert!(html.contains(&tn("settings.pairing.devices", 2, &[])));
        assert!(
            !html.contains(&t("settings.pairing.confirmTitle")),
            "asks only after the switch"
        );
    }
}
