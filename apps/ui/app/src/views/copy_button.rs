//! A button that copies text, disabled with the reason where the clipboard
//! cannot be reached.

use components::icon::{Check, Copy};
use dioxus::prelude::*;
use platform::{Platform, PlatformError};

use crate::capabilities::use_platform;
use crate::i18n::t;

/// Copy `text` with this machine's clipboard.
pub async fn copy(platform: &Platform, text: &str) -> Result<(), PlatformError> {
    platform.clipboard.write_text(text).await
}

#[component]
pub fn CopyButton(text: String, label: Option<String>) -> Element {
    let label = label.unwrap_or_else(|| t("common.copy"));
    let platform = use_platform();
    let mut copied = use_signal(|| false);
    let why = platform.clipboard.unavailable();
    rsx! {
        button {
            r#type: "button",
            class: "inline-flex items-center gap-1 rounded-md px-2 py-1 text-sm hover:bg-neutral-100 disabled:opacity-50",
            disabled: why.is_some(),
            title: why.unwrap_or_default(),
            onclick: move |_| {
                let platform = platform.clone();
                let text = text.clone();
                async move {
                    if copy(&platform, &text).await.is_ok() {
                        copied.set(true);
                    }
                }
            },
            if copied() {
                Check { class: "size-4" }
                {t("common.copied")}
            } else {
                Copy { class: "size-4" }
                {label}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use platform::fake::{Call, Cap, FakePlatform};

    use super::*;

    #[derive(Clone, Props)]
    struct Harness {
        platform: Platform,
    }

    impl PartialEq for Harness {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    fn harness(props: Harness) -> Element {
        use_context_provider(|| props.platform.clone());
        rsx! { CopyButton { text: "cargo test" } }
    }

    fn render(platform: Platform) -> String {
        let mut dom = VirtualDom::new_with_props(harness, Harness { platform });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn copying_writes_the_text_to_the_clipboard() {
        let fake = FakePlatform::new();
        block_on(copy(&fake.platform(), "cargo test")).unwrap();
        assert_eq!(fake.calls(), [Call::WriteText("cargo test".into())]);
    }

    #[test]
    fn the_button_is_enabled_where_the_clipboard_works() {
        let html = render(FakePlatform::new().platform());
        assert!(html.contains("Copy"), "{html}");
        assert!(!html.contains("disabled="), "{html}");
    }

    #[test]
    fn the_button_says_why_where_the_clipboard_is_out_of_reach() {
        let fake = FakePlatform::new().without(Cap::Clipboard, "No clipboard here");
        let html = render(fake.platform());
        assert!(html.contains("disabled=true"), "{html}");
        assert!(html.contains("No clipboard here"), "{html}");
    }
}
