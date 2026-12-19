//! The rail's Usage section: each provider account's meters, balances and
//! counts as the provider last reported them (Issue #555), and their
//! history (Issue #557), and the board that warns when a meter burns
//! fast (Issue #558), agent spend against its caps (Issue #559), and the
//! memory that local models need (Issue #560), and a share card image of
//! the meters (Issue #561).

mod board;
mod budget;
mod history;
mod local;
mod models;
pub mod tray;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    BudgetStatus, InboxEvent, InboxKind, LocalMemory, UsageAccount, UsageBalance, UsageBoardRow,
    UsageHistory, UsageMeter, UsageProviderKind,
};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{count, money, percent, relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, Load, OUTLINE, PRIMARY};

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const BADGE: &str = "inline-flex items-center rounded-md bg-secondary px-1.5 py-0.5 text-[11px] font-normal text-secondary-foreground";
// i18n: not translatable (host paths).
const LIST: &str = "/api/usage";
// i18n: not translatable (host paths).
const REFRESH: &str = "/api/usage/refresh";
// i18n: not translatable (host paths).
const HISTORY: &str = "/api/usage/history";
// i18n: not translatable
const BOARD: &str = "/api/usage/board";
// i18n: not translatable
const BUDGET: &str = "/api/usage/budget";
// i18n: not translatable
const LOCAL: &str = "/api/usage/local";
// i18n: not translatable (the host path and the saved file's name).
const CARD: &str = "/api/usage/card.png";
// i18n: not translatable
const CARD_FILE: &str = "ingenious-usage.png";
/// The account the host files a provider's single key under.
// i18n: not translatable (the host's account id).
const DEFAULT_ACCOUNT: &str = "default";

/// How close a meter is to its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Below 70 percent.
    Fine,
    /// From 70 to below 90 percent.
    Watch,
    /// 90 percent or more.
    Near,
}

/// Where the host serves the share card.
pub fn card_url(base: &str) -> String {
    format!("{}{CARD}", base.trim_end_matches('/'))
}

/// The tone of a meter at `percent` (0 to 100).
pub fn tone(percent: f64) -> Tone {
    if percent >= 90.0 {
        Tone::Near
    } else if percent >= 70.0 {
        Tone::Watch
    } else {
        Tone::Fine
    }
}

/// The highest meter reading across every account, if any account reports
/// a meter; it colours the page's summary.
pub fn worst(accounts: &[UsageAccount]) -> Option<f64> {
    accounts
        .iter()
        .filter_map(|a| a.report.as_ref())
        .flat_map(|r| r.meters.iter().map(|m| m.percent))
        .filter(|p| p.is_finite())
        .reduce(f64::max)
}

fn tone_text(tone: Tone) -> &'static str {
    match tone {
        Tone::Fine => "text-emerald-600 dark:text-emerald-400",
        Tone::Watch => "text-amber-600 dark:text-amber-400",
        Tone::Near => "text-destructive",
    }
}

fn tone_bar(tone: Tone) -> &'static str {
    match tone {
        Tone::Fine => "h-full rounded-full bg-emerald-500",
        Tone::Watch => "h-full rounded-full bg-amber-500",
        Tone::Near => "h-full rounded-full bg-destructive",
    }
}

fn tone_label(tone: Tone) -> String {
    match tone {
        Tone::Fine => t("usage.page.tone.fine"),
        Tone::Watch => t("usage.page.tone.watch"),
        Tone::Near => t("usage.page.tone.near"),
    }
}

/// A meter's name; an id the page does not know shows as the host sent it.
fn meter_name(label: &str) -> String {
    match label {
        "key_limit" => t("usage.meter.keyLimit"),
        "token_pass" => t("usage.meter.tokenPass"),
        other => other.to_owned(),
    }
}

/// A balance's name; an id the page does not know shows as the host sent it.
fn balance_name(label: &str) -> String {
    match label {
        "spent" => t("usage.balance.spent"),
        "spent_today" => t("usage.balance.spentToday"),
        "spent_this_week" => t("usage.balance.spentThisWeek"),
        "spent_this_month" => t("usage.balance.spentThisMonth"),
        "remaining" => t("usage.balance.remaining"),
        "balance" => t("usage.balance.balance"),
        "granted" => t("usage.balance.granted"),
        "topped_up" => t("usage.balance.toppedUp"),
        "cash" => t("usage.balance.cash"),
        "voucher" => t("usage.balance.voucher"),
        other => other.to_owned(),
    }
}

/// An account's heading: the provider's name, with the account's own name
/// when it is not the provider's single account.
fn account_title(provider_name: &str, account: &str) -> String {
    if account == DEFAULT_ACCOUNT {
        provider_name.to_owned()
    } else {
        tf(
            "usage.account.named",
            &[("provider", provider_name), ("account", account)],
        )
    }
}

fn kind_name(kind: UsageProviderKind) -> String {
    match kind {
        UsageProviderKind::ApiKey => t("usage.kind.apiKey"),
        UsageProviderKind::Credits => t("usage.kind.credits"),
        UsageProviderKind::Subscription => t("usage.kind.subscription"),
    }
}

/// The system notification for a usage alert, when notifications are on;
/// other inbox events keep to the inbox.
pub fn alert_notification(event: &InboxEvent, stored: Option<&str>) -> Option<(String, String)> {
    (event.kind == InboxKind::UsageAlert && crate::settings::basics::notifications_on(stored))
        .then(|| crate::messages::inbox_notification(event))
}

#[component]
pub fn UsagePage() -> Element {
    let host = use_host();
    let mut accounts = use_signal(|| Load::<Vec<UsageAccount>>::Reading);
    let mut refreshing = use_signal(|| false);
    let mut refresh_error = use_signal(|| None::<String>);
    let mut history = use_signal(|| Load::<Vec<UsageHistory>>::Reading);
    let mut board = use_signal(|| Load::<Vec<UsageBoardRow>>::Reading);
    let mut spend = use_signal(|| None::<BudgetStatus>);
    let mut local_memory = use_signal(|| None::<LocalMemory>);
    // Bumped after a refresh, so the history is read again.
    let mut readings = use_signal(|| 0u32);

    let read_host = host.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        async move {
            accounts.set(match host.get::<Vec<UsageAccount>>(LIST).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let history_host = host.clone();
    let _history = use_resource(move || {
        let host = history_host.clone();
        let _ = readings();
        async move {
            history.set(match host.get::<Vec<UsageHistory>>(HISTORY).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let board_host = host.clone();
    let _board = use_resource(move || {
        let host = board_host.clone();
        let _ = readings();
        async move {
            board.set(match host.get::<Vec<UsageBoardRow>>(BOARD).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let budget_host = host.clone();
    let _budget = use_resource(move || {
        let host = budget_host.clone();
        let _ = readings();
        async move {
            // Without caps, or when the host cannot say, the page shows none.
            spend.set(host.get::<BudgetStatus>(BUDGET).await.ok());
        }
    });

    let local_host = host.clone();
    let _local = use_resource(move || {
        let host = local_host.clone();
        let _ = readings();
        async move {
            // Shown only when the host can read the memory or has a runtime.
            local_memory.set(host.get::<LocalMemory>(LOCAL).await.ok());
        }
    });

    let refresh_host = host.clone();
    let refresh = move |_| {
        let host = refresh_host.clone();
        refreshing.set(true);
        refresh_error.set(None);
        spawn(async move {
            match host.post_for::<Vec<UsageAccount>>(REFRESH).await {
                Ok(found) => {
                    accounts.set(Load::Ready(found));
                    readings += 1;
                }
                Err(e) => refresh_error.set(Some(host_error(&e))),
            }
            refreshing.set(false);
        });
    };

    let card_href = card_url(host.base());
    let list = accounts();
    let failed = match &list {
        Load::Failed(e) => Some(e.clone()),
        _ => None,
    };
    let ranked = board();
    let board_failed = match &ranked {
        Load::Failed(e) => Some(e.clone()),
        _ => None,
    };
    let past = history();
    let history_failed = match &past {
        Load::Failed(e) => Some(e.clone()),
        _ => None,
    };

    rsx! {
        main { class: "mx-auto flex w-full max-w-3xl flex-col gap-4 overflow-y-auto px-4 py-6",
            div { class: "flex items-center justify-between gap-2",
                div {
                    h2 { class: "text-xl font-semibold", {t("layout.section.usage")} }
                    p { class: NOTE, {t("usage.page.about")} }
                }
                div { class: "flex items-center gap-2",
                a {
                    class: OUTLINE,
                    href: "{card_href}",
                    download: CARD_FILE,
                    title: t("usage.card.about"),
                    Icon { icon: IconType::Download, class: "size-4" }
                    {t("usage.card.download")}
                }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    disabled: refreshing(),
                    onclick: refresh,
                    Icon { icon: IconType::RefreshCcw, class: "size-4" }
                    if refreshing() {
                        {t("usage.page.refreshing")}
                    } else {
                        {t("usage.page.refresh")}
                    }
                }
                }
            }
            Failure { text: failed }
            Failure { text: refresh_error() }
            if let Some(status) = spend().filter(|s| !s.lines.is_empty()) {
                budget::BudgetSection { status }
            }
            if let Some(memory) = local_memory().filter(|m| m.ram.is_some() || !m.runtimes.is_empty()) {
                local::LocalSection { memory }
            }
            match &list {
                Load::Reading => rsx! {
                    p { class: NOTE, {t("common.loading")} }
                },
                Load::Failed(_) => rsx! {},
                Load::Ready(all) => rsx! {
                    Summary { accounts: all.clone() }
                    Failure { text: board_failed.clone() }
                    if let Load::Ready(rows) = &ranked {
                        if !rows.is_empty() {
                            board::Board {
                                rows: rows.clone(),
                                on_checked: move |found: Vec<UsageAccount>| {
                                    accounts.set(Load::Ready(found));
                                    readings += 1;
                                },
                            }
                        }
                    }
                    for account in all.iter() {
                        AccountCard {
                            key: "{account.provider}/{account.account}",
                            account: account.clone(),
                        }
                    }
                },
            }
            Failure { text: history_failed }
            if let Load::Ready(past) = &past {
                history::HistorySection { history: past.clone() }
            }
            models::ModelStatsSection {}
        }
    }
}

/// The worst meter across every account, coloured by how close it is.
#[component]
fn Summary(accounts: Vec<UsageAccount>) -> Element {
    let Some(highest) = worst(&accounts) else {
        let configured = accounts.iter().any(|a| a.configured);
        let text = if configured {
            t("usage.page.noMeters")
        } else {
            t("usage.page.noneConfigured")
        };
        return rsx! {
            section { class: "rounded-lg border p-4",
                p { class: NOTE, {text} }
            }
        };
    };
    let level = tone(highest);
    rsx! {
        section {
            "aria-label": t("usage.page.summary"),
            class: "flex items-center justify-between gap-3 rounded-lg border p-4",
            div {
                p { class: "text-sm font-medium", {t("usage.page.summary")} }
                p { class: "text-sm {tone_text(level)}", {tone_label(level)} }
            }
            p { class: "text-2xl font-semibold tabular-nums {tone_text(level)}",
                {percent(highest / 100.0)}
            }
        }
    }
}

#[component]
fn AccountCard(account: UsageAccount) -> Element {
    let title = account_title(&account.provider_name, &account.account);
    let body = if !account.configured {
        rsx! {
            div { class: "flex flex-col gap-2",
                p { class: NOTE, {t("usage.account.noKey")} }
                div {
                    Link {
                        class: PRIMARY,
                        to: Route::Settings { section: "providers".into() },
                        {t("usage.account.addKey")}
                    }
                }
            }
        }
    } else if let Some(report) = &account.report {
        let requests = report.requests;
        let tokens = report.tokens;
        rsx! {
            if !report.meters.is_empty() {
                ul { class: "flex flex-col gap-3",
                    for meter in report.meters.iter() {
                        MeterRow { key: "{meter.label}", meter: meter.clone() }
                    }
                }
            }
            if !report.balances.is_empty() {
                dl { class: "grid grid-cols-2 gap-x-4 gap-y-1 text-sm",
                    for balance in report.balances.iter() {
                        BalanceRow {
                            key: "{balance.label}/{balance.currency}",
                            balance: balance.clone(),
                        }
                    }
                }
            }
            if let Some(requests) = requests {
                p { class: NOTE,
                    {tn("usage.account.requests", requests as i64, &[("count", &count(requests))])}
                }
            }
            if let Some(tokens) = tokens {
                p { class: NOTE,
                    {tn("usage.account.tokens", tokens as i64, &[("count", &count(tokens))])}
                }
            }
            p { class: SMALL,
                {tf("usage.account.updated", &[("when", &relative(report.fetched_at))])}
            }
        }
    } else {
        rsx! {
            p { class: NOTE, {t("usage.account.notYet")} }
        }
    };
    let next = account
        .next_poll_at
        .map(|at| tf("usage.account.nextCheck", &[("when", &relative(at))]));
    rsx! {
        section {
            "aria-label": title.clone(),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-center justify-between gap-2",
                h3 { class: "font-medium", {title.clone()} }
                span { class: BADGE, {kind_name(account.kind)} }
            }
            {body}
            if let Some(error) = account.last_error.clone() {
                p { role: "alert", class: "text-sm text-destructive",
                    {tf("usage.account.lastError", &[("error", &error)])}
                }
            }
            if let Some(next) = next {
                p { class: SMALL, {next} }
            }
        }
    }
}

#[component]
fn MeterRow(meter: UsageMeter) -> Element {
    let level = tone(meter.percent);
    let width = meter.percent.clamp(0.0, 100.0);
    let name = meter_name(&meter.label);
    rsx! {
        li { class: "flex flex-col gap-1",
            div { class: "flex items-center justify-between gap-2 text-sm",
                span { {name.clone()} }
                span { class: "tabular-nums {tone_text(level)}", {percent(meter.percent / 100.0)} }
            }
            div {
                role: "progressbar",
                "aria-label": name,
                aria_valuemin: "0",
                aria_valuemax: "100",
                aria_valuenow: "{width}",
                class: "h-2 w-full overflow-hidden rounded-full bg-secondary",
                div { class: tone_bar(level), style: "width: {width}%" }
            }
            if let Some(at) = meter.resets_at {
                p { class: SMALL, {tf("usage.meter.resets", &[("when", &relative(at))])} }
            }
        }
    }
}

#[component]
fn BalanceRow(balance: UsageBalance) -> Element {
    rsx! {
        dt { class: "text-muted-foreground", {balance_name(&balance.label)} }
        dd { class: "text-right tabular-nums", {money(balance.amount, &balance.currency)} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::UsageReport;

    #[test]
    fn the_share_card_comes_from_the_host() {
        assert_eq!(
            card_url("http://127.0.0.1:3000/"),
            "http://127.0.0.1:3000/api/usage/card.png"
        );
    }

    #[test]
    fn only_usage_alerts_become_notifications_and_only_when_they_are_on() {
        let mut event = InboxEvent {
            id: "e1".into(),
            kind: InboxKind::UsageAlert,
            title: "Codex: weekly passed 90%".into(),
            link: Some("/usage".into()),
            session_id: None,
            call_id: None,
            read: false,
            created_at: 0,
        };
        let (_, body) = alert_notification(&event, None).unwrap();
        assert_eq!(body, event.title);
        assert!(alert_notification(&event, Some("off")).is_none());
        event.kind = InboxKind::RunFinished;
        assert!(alert_notification(&event, None).is_none());
    }

    fn account(name: &str, meters: &[f64]) -> UsageAccount {
        UsageAccount {
            provider: name.into(),
            provider_name: name.into(),
            kind: UsageProviderKind::ApiKey,
            account: DEFAULT_ACCOUNT.into(),
            configured: true,
            report: Some(UsageReport {
                provider: name.into(),
                account: DEFAULT_ACCOUNT.into(),
                meters: meters
                    .iter()
                    .map(|p| UsageMeter {
                        label: "key_limit".into(),
                        percent: *p,
                        resets_at: None,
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
    fn a_meter_turns_amber_at_seventy_and_red_at_ninety() {
        assert_eq!(tone(0.0), Tone::Fine);
        assert_eq!(tone(69.9), Tone::Fine);
        assert_eq!(tone(70.0), Tone::Watch);
        assert_eq!(tone(89.9), Tone::Watch);
        assert_eq!(tone(90.0), Tone::Near);
        assert_eq!(tone(140.0), Tone::Near);
    }

    #[test]
    fn the_summary_takes_the_worst_meter_of_any_account() {
        let accounts = vec![account("a", &[12.0, 40.0]), account("b", &[91.5])];
        assert_eq!(worst(&accounts), Some(91.5));
    }

    #[test]
    fn accounts_without_meters_leave_no_summary() {
        let mut empty = account("a", &[]);
        assert_eq!(worst(std::slice::from_ref(&empty)), None);
        empty.report = None;
        assert_eq!(worst(&[empty]), None);
    }

    #[test]
    fn an_unknown_label_shows_as_sent() {
        assert_eq!(meter_name("daily_requests"), "daily_requests");
        assert_eq!(balance_name("bonus"), "bonus");
    }
}
