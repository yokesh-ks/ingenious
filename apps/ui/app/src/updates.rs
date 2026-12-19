//! Newer releases (PRD 2.0 §2, issue #578). The host reads the latest
//! release from GitHub Releases; the Settings Server page says whether this
//! build is current and links to the release, and the desktop app raises
//! one notification for each newer version it learns of.

use dioxus::prelude::*;
use platform::Platform;
use protocol::types::UpdateCheck;
use transport::Host;

use crate::i18n::{t, tf};
use crate::inbox::Inbox;

/// Where the host answers whether a newer release is out.
pub const PATH: &str = "/api/updates";
/// The preference holding the last version the person was told about.
const NOTIFIED: &str = "update-notified";
/// Where a clicked update notification opens.
pub const SETTINGS: &str = "/settings/server";

/// Whether this build was signed; the release workflow sets
/// `INGENIOUS_SIGNED` only when it signs.
pub const SIGNED: bool = option_env!("INGENIOUS_SIGNED").is_some();

/// How this build is labelled in Settings.
pub fn build_label(signed: bool) -> String {
    t(if signed {
        "updates.signed"
    } else {
        "updates.unsigned"
    })
}

/// One line on where this build stands.
pub fn summary(check: &UpdateCheck) -> String {
    match &check.latest {
        _ if !check.checking => t("updates.off"),
        Some(version) if check.newer => tf("updates.available", &[("version", version)]),
        _ => t("updates.upToDate"),
    }
}

/// The version to tell the person about, when the check found one they
/// have not been told about yet. `notified` is the last one they were.
pub fn to_announce<'a>(check: &'a UpdateCheck, notified: Option<&str>) -> Option<&'a str> {
    let latest = check.latest.as_deref().filter(|_| check.newer)?;
    (notified != Some(latest)).then_some(latest)
}

/// Ask the host once whether a newer release is out and, when it is one
/// the person hasn't heard of, raise a notification that opens Settings.
pub async fn announce(platform: Platform, host: Host, mut inbox: Inbox) {
    let Ok(check) = host.get::<UpdateCheck>(PATH).await else {
        return;
    };
    let stored = platform
        .preferences
        .get(crate::settings::basics::NOTIFICATIONS);
    if !crate::settings::basics::notifications_on(stored.as_deref()) {
        return;
    }
    let notified = platform.preferences.get(NOTIFIED);
    let Some(version) = to_announce(&check, notified.as_deref()) else {
        return;
    };
    let _ = platform.preferences.set(NOTIFIED, version);
    let title = tf("updates.notice.title", &[("version", version)]);
    let body = t("updates.notice.body");
    let open = t("inbox.notification.open");
    let clicked = platform
        .notifications
        .notify_to_open(&title, &body, &open)
        .await;
    if matches!(clicked, Ok(true)) {
        let _ = platform.window.focus().await;
        inbox.opened.set(Some(SETTINGS.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(latest: Option<&str>, newer: bool) -> UpdateCheck {
        UpdateCheck {
            current: "2.0.0".into(),
            latest: latest.map(Into::into),
            newer,
            url: latest.map(|_| "https://example.test/r".into()),
            checking: true,
        }
    }

    #[test]
    fn the_summary_names_a_newer_version_or_says_current() {
        assert_eq!(
            summary(&check(Some("2.1.0"), true)),
            "Version 2.1.0 is available"
        );
        assert_eq!(summary(&check(Some("2.0.0"), false)), "Up to date");
        assert_eq!(summary(&check(None, false)), "Up to date");
        let off = UpdateCheck {
            checking: false,
            ..UpdateCheck::default()
        };
        assert_eq!(summary(&off), "Not checked on this host");
    }

    #[test]
    fn each_newer_version_is_announced_once() {
        let newer = check(Some("2.1.0"), true);
        assert_eq!(to_announce(&newer, None), Some("2.1.0"));
        assert_eq!(to_announce(&newer, Some("2.0.5")), Some("2.1.0"));
        assert_eq!(to_announce(&newer, Some("2.1.0")), None);
        assert_eq!(to_announce(&check(Some("2.0.0"), false), None), None);
    }

    #[test]
    fn unsigned_builds_say_so() {
        assert_eq!(build_label(false), "Unsigned build");
        assert_eq!(build_label(true), "Signed build");
    }
}
