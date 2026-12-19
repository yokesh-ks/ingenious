//! The usage gauge in the desktop tray or menu bar (PRD 2.0 §14, issue
//! #577): the icon fills with the worst meter, and its menu lists each
//! account's worst meter and when it resets. Choosing an account, or Open
//! Usage, brings the window forward on the Usage page.

use std::time::Duration;

use dioxus::prelude::*;
use platform::TrayUsage;
use protocol::types::{UsageAccount, UsageMeter};
use transport::{Connector, DefaultConnector};

use super::{LIST, account_title, worst};
use crate::i18n::{percent, relative, t, tf};

/// How often the tray reads the meters again. The host itself asks the
/// providers on its own schedule, so this only picks up what it found.
const POLL: Duration = Duration::from_secs(5 * 60);
/// Where a chosen row opens.
const USAGE: &str = "/usage";

/// A meter reading in whole percent, as the tray has little room.
fn whole(used: f64) -> String {
    percent(used.round() / 100.0)
}

/// An account's highest meter, if it reports one.
fn worst_meter(account: &UsageAccount) -> Option<&UsageMeter> {
    account
        .report
        .as_ref()?
        .meters
        .iter()
        .filter(|meter| meter.percent.is_finite())
        .max_by(|a, b| a.percent.total_cmp(&b.percent))
}

/// An account's row in the tray menu.
pub fn account_row(account: &UsageAccount) -> String {
    let name = account_title(&account.provider_name, &account.account);
    let Some(meter) = worst_meter(account) else {
        let key = if account.report.is_some() {
            "usage.tray.noMeter"
        } else {
            "usage.tray.unread"
        };
        return tf(key, &[("account", &name)]);
    };
    let used = whole(meter.percent);
    match meter.resets_at {
        Some(at) => tf(
            "usage.tray.resets",
            &[
                ("account", &name),
                ("percent", &used),
                ("when", &relative(at)),
            ],
        ),
        None => tf("usage.tray.used", &[("account", &name), ("percent", &used)]),
    }
}

/// What the tray shows for these accounts. Accounts the host does not ask
/// stay out; with none left, the tray shows no gauge.
pub fn tray_usage(accounts: &[UsageAccount]) -> Option<TrayUsage> {
    let asked: Vec<UsageAccount> = accounts.iter().filter(|a| a.configured).cloned().collect();
    if asked.is_empty() {
        return None;
    }
    let highest = worst(&asked);
    let summary = match highest {
        Some(highest) => tf("usage.tray.summary", &[("percent", &whole(highest))]),
        None => t("usage.tray.noMeters"),
    };
    Some(TrayUsage {
        worst: highest.map(|p| p.clamp(0.0, 100.0).round() as u8),
        summary,
        accounts: asked
            .iter()
            .map(|a| (format!("{}/{}", a.provider, a.account), account_row(a)))
            .collect(),
        open: t("usage.tray.open"),
    })
}

/// Keep the tray's usage gauge current, on the desktop app; other targets
/// have no tray and do nothing.
pub fn use_usage_tray() {
    let platform = crate::capabilities::use_platform();
    let host = crate::host::use_host();
    let inbox = use_hook(try_consume_context::<crate::inbox::Inbox>);
    let choices = platform.clone();
    crate::capabilities::use_tray_choices(move |_| {
        let platform = choices.clone();
        spawn(async move {
            let _ = platform.window.focus().await;
            if let Some(mut inbox) = inbox {
                inbox.opened.set(Some(USAGE.to_owned()));
            }
        });
    });
    use_future(move || {
        let platform = platform.clone();
        let host = host.clone();
        async move {
            if !cfg!(feature = "desktop") {
                return;
            }
            let timer = DefaultConnector::default();
            loop {
                if let Ok(accounts) = host.get::<Vec<UsageAccount>>(LIST).await
                    && let Some(usage) = tray_usage(&accounts)
                {
                    let _ = platform.tray.show_usage(&usage).await;
                }
                timer.sleep(POLL).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use protocol::types::{UsageProviderKind, UsageReport};

    use super::*;

    fn account(provider: &str, meters: &[(f64, Option<i64>)], configured: bool) -> UsageAccount {
        UsageAccount {
            provider: provider.into(),
            provider_name: provider.into(),
            kind: UsageProviderKind::Subscription,
            account: super::super::DEFAULT_ACCOUNT.into(),
            configured,
            report: Some(UsageReport {
                provider: provider.into(),
                account: super::super::DEFAULT_ACCOUNT.into(),
                meters: meters
                    .iter()
                    .map(|(percent, resets_at)| UsageMeter {
                        label: "weekly".into(),
                        percent: *percent,
                        resets_at: *resets_at,
                    })
                    .collect(),
                balances: Vec::new(),
                requests: None,
                tokens: None,
                models: Vec::new(),
                fetched_at: 0,
            }),
            last_error: None,
            next_poll_at: None,
        }
    }

    #[test]
    fn the_icon_takes_the_worst_meter_of_the_asked_accounts() {
        let usage = tray_usage(&[
            account("Codex", &[(40.0, None), (72.4, None)], true),
            account("Claude", &[(15.0, None)], true),
            account("Off", &[(99.0, None)], false),
        ])
        .unwrap();
        assert_eq!(usage.worst, Some(72));
        assert_eq!(usage.summary, "Highest limit: 72% used");
        assert_eq!(usage.open, "Open Usage");
        assert_eq!(
            usage.accounts,
            vec![
                ("Codex/default".to_owned(), "Codex: 72% used".to_owned()),
                ("Claude/default".to_owned(), "Claude: 15% used".to_owned()),
            ]
        );
        assert!(tray_usage(&[account("Off", &[(10.0, None)], false)]).is_none());
    }

    #[test]
    fn a_row_says_when_its_meter_resets_or_that_none_is_read() {
        let soon = crate::i18n::now_millis() + 2 * 60 * 60 * 1000;
        let row = account_row(&account("Codex", &[(50.0, Some(soon))], true));
        assert!(row.starts_with("Codex: 50% used, resets "), "{row}");
        assert_eq!(
            account_row(&account("Codex", &[], true)),
            "Codex: no limits reported"
        );
        let mut unread = account("Codex", &[], true);
        unread.report = None;
        assert_eq!(account_row(&unread), "Codex: not read yet");
        let none = tray_usage(&[account("Codex", &[], true)]).unwrap();
        assert_eq!(none.worst, None);
        assert_eq!(none.summary, "No usage limits reported");
    }
}
