//! Pairing a browser with a host (PRD 2.0 §15 Settings → Pairing, issue
//! #635): the host's pairing link opens this page, which claims the code,
//! keeps the device token the host hands back and opens the app, which
//! then sends that token with every request.

use dioxus::prelude::*;
use protocol::types::{PairRequest, PairedDevice};

use crate::capabilities::use_platform;
use crate::host::{PAIRING_TOKEN, use_host};
use crate::i18n::t;
use crate::messages::host_error;

/// What the page shows.
#[derive(Clone, Debug, PartialEq)]
pub enum PairState {
    Pairing,
    Paired,
    Failed(String),
}

/// The request a browser sends to claim `code`.
pub fn claim(code: &str) -> PairRequest {
    PairRequest {
        code: code.trim().to_owned(),
        // i18n: not translatable (the name the host lists until the user renames it).
        name: "Browser".to_owned(),
        // i18n: not translatable (the host's name for the kind of device).
        platform: Some("web".to_owned()),
    }
}

#[component]
pub fn PairPage(code: String) -> Element {
    let host = use_host();
    let platform = use_platform();
    let mut state = use_signal(|| PairState::Pairing);
    let _claim = use_resource(move || {
        let host = host.clone();
        let platform = platform.clone();
        let code = code.clone();
        async move {
            if code.trim().is_empty() {
                state.set(PairState::Failed(t("pairing.page.noCode")));
                return;
            }
            match host
                .post::<_, PairedDevice>("/api/pairing/claim", &claim(&code))
                .await
            {
                Ok(paired) => match platform.preferences.set(PAIRING_TOKEN, &paired.token) {
                    Ok(()) => {
                        state.set(PairState::Paired);
                        // Start again as the paired device, from the home page.
                        // i18n: not translatable (a script).
                        document::eval("window.location.replace('/')");
                    }
                    Err(_) => state.set(PairState::Failed(t("pairing.page.cannotKeep"))),
                },
                Err(e) => state.set(PairState::Failed(host_error(&e))),
            }
        }
    });
    rsx! { PairView { state: state() } }
}

/// The page for a pairing in `state`.
#[component]
pub fn PairView(state: PairState) -> Element {
    rsx! {
        main { class: "mx-auto flex min-h-svh max-w-md flex-col justify-center gap-3 px-6",
            h1 { class: "text-xl font-semibold", {t("pairing.page.title")} }
            match state {
                PairState::Pairing => rsx! {
                    p { class: "text-sm text-muted-foreground", role: "status", {t("pairing.page.pairing")} }
                },
                PairState::Paired => rsx! {
                    p { class: "text-sm text-muted-foreground", role: "status", {t("pairing.page.paired")} }
                },
                PairState::Failed(why) => rsx! {
                    p { class: "text-sm text-destructive", role: "alert", "{why}" }
                    p { class: "text-sm text-muted-foreground", {t("pairing.page.tryAgain")} }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_claims_the_code_as_a_web_device() {
        let request = claim(" 123456 ");
        assert_eq!(request.code, "123456");
        assert_eq!(request.platform.as_deref(), Some("web"));
    }

    #[test]
    fn a_failed_claim_says_why_and_what_to_do() {
        fn app() -> Element {
            rsx! { PairView { state: PairState::Failed("the code expired".into()) } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("the code expired"), "{html}");
        assert!(html.contains("Pair this browser"), "{html}");
        assert!(html.contains("refresh"), "{html}");
    }
}
