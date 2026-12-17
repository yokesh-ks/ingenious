//! Customers (#495): contacts that work items can be linked to. The
//! Customers page lists and edits them; an item's panel shows the ones it
//! is linked to and links more.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{Customer, LinkCustomerRequest, SaveCustomerRequest, WorkItem};

use crate::host::use_host;
use crate::i18n::{t, tf, tn};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, PRIMARY};
use crate::shell::encode;

// i18n: not translatable (host paths)
const CUSTOMERS_PATH: &str = "/api/customers";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";
const CHIP: &str = "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs";

/// The customers in `ids`, in that order, that `all` still holds.
pub fn linked(ids: &[String], all: &[Customer]) -> Vec<Customer> {
    ids.iter()
        .filter_map(|id| all.iter().find(|c| &c.id == id).cloned())
        .collect()
}

/// The customers in `all` not in `ids`, which the item can be linked to.
pub fn unlinked(ids: &[String], all: &[Customer]) -> Vec<Customer> {
    all.iter()
        .filter(|c| !ids.contains(&c.id))
        .cloned()
        .collect()
}

/// Reads the customers again whenever `version` moves.
fn use_customers(version: Signal<u32>) -> Signal<Load<Vec<Customer>>> {
    let host = use_host();
    let mut found = use_signal(|| Load::Reading);
    let _read = use_resource(move || {
        let _ = version();
        let host = host.clone();
        async move {
            found.set(match host.get::<Vec<Customer>>(CUSTOMERS_PATH).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    found
}

/// The Customers page: each customer, then the form for a new one.
#[component]
pub fn CustomersPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let customers = use_customers(version);
    let mut editing = use_signal(|| None::<Customer>);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.customers.intro")} }
            match customers() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.customers.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(all) => rsx! {
                    if all.is_empty() {
                        p { class: NOTE, {t("work.customers.none")} }
                    }
                    for customer in all {
                        CustomerCard {
                            key: "{customer.id}",
                            customer: customer.clone(),
                            onedit: move |customer| editing.set(Some(customer)),
                            onchanged: move |_| version += 1,
                        }
                    }
                },
            }
            CustomerForm {
                key: "{editing().map(|c| c.id).unwrap_or_default()}",
                initial: editing(),
                onsaved: move |_| {
                    editing.set(None);
                    version += 1;
                },
                oncancel: move |_| editing.set(None),
            }
        }
    }
}

/// One customer: who they are, how many items are theirs, and ways to
/// change them.
#[component]
fn CustomerCard(
    customer: Customer,
    onedit: EventHandler<Customer>,
    onchanged: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let path = format!("{CUSTOMERS_PATH}/{}", encode(&customer.id));
    let delete = move |_| {
        let host = host.clone();
        let path = path.clone();
        error.set(None);
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => onchanged.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let mut who = Vec::new();
    if !customer.company.is_empty() {
        who.push(customer.company.clone());
    }
    if !customer.email.is_empty() {
        who.push(customer.email.clone());
    }
    let who = who.join(" · ");
    let items = tn("work.customers.items", i64::from(customer.item_count), &[]);
    let edit_customer = customer.clone();
    rsx! {
        section { class: CARD, "data-customer": "{customer.id}",
            div { class: "flex items-start justify-between gap-2",
                div { class: "flex flex-col gap-0.5",
                    h3 { class: "text-sm font-medium", "{customer.name}" }
                    if !who.is_empty() {
                        span { class: SMALL, "{who}" }
                    }
                    span { class: SMALL, "{items}" }
                    if !customer.notes.is_empty() {
                        p { class: "whitespace-pre-wrap pt-1 text-sm", "{customer.notes}" }
                    }
                }
                div { class: "flex items-center gap-1",
                    button {
                        class: GHOST,
                        r#type: "button",
                        "aria-label": tf("work.customers.edit", &[("name", &customer.name)]),
                        onclick: move |_| onedit.call(edit_customer.clone()),
                        Icon { icon: IconType::Pencil, class: "size-4" }
                    }
                    button {
                        class: DANGER,
                        r#type: "button",
                        "aria-label": tf("work.customers.delete", &[("name", &customer.name)]),
                        onclick: delete,
                        Icon { icon: IconType::Trash2, class: "size-4" }
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

/// The form that adds a customer, or changes `initial`.
#[component]
fn CustomerForm(
    initial: Option<Customer>,
    onsaved: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    let host = use_host();
    let start = initial.clone();
    let mut name = use_signal(|| start.as_ref().map(|c| c.name.clone()).unwrap_or_default());
    let mut email = use_signal(|| start.as_ref().map(|c| c.email.clone()).unwrap_or_default());
    let mut company = use_signal(|| {
        start
            .as_ref()
            .map(|c| c.company.clone())
            .unwrap_or_default()
    });
    let mut notes = use_signal(|| start.as_ref().map(|c| c.notes.clone()).unwrap_or_default());
    let mut error = use_signal(|| None::<String>);
    let id = initial.as_ref().map(|c| c.id.clone());
    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let id = id.clone();
        let body = SaveCustomerRequest {
            name: name(),
            email: email(),
            company: company(),
            notes: notes(),
        };
        error.set(None);
        spawn(async move {
            let saved = match &id {
                Some(id) => {
                    host.put::<_, Customer>(&format!("{CUSTOMERS_PATH}/{}", encode(id)), &body)
                        .await
                }
                None => host.post::<_, Customer>(CUSTOMERS_PATH, &body).await,
            };
            match saved {
                Ok(_) => {
                    if id.is_none() {
                        name.set(String::new());
                        email.set(String::new());
                        company.set(String::new());
                        notes.set(String::new());
                    }
                    onsaved.call(());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let heading = if initial.is_some() {
        t("work.customers.change")
    } else {
        t("work.customers.new")
    };
    rsx! {
        form { class: CARD, "data-form": "customer", onsubmit: save,
            h3 { class: "text-sm font-medium", "{heading}" }
            div { class: "grid grid-cols-2 gap-3",
                label { class: LABEL,
                    {t("work.customers.name")}
                    input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
                }
                label { class: LABEL,
                    {t("work.customers.company")}
                    input { class: INPUT, value: "{company}", oninput: move |e| company.set(e.value()) }
                }
            }
            label { class: LABEL,
                {t("work.customers.email")}
                input { class: INPUT, r#type: "email", value: "{email}", oninput: move |e| email.set(e.value()) }
            }
            label { class: LABEL,
                {t("work.customers.notes")}
                textarea { class: "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm", value: "{notes}", oninput: move |e| notes.set(e.value()) }
            }
            div { class: "flex gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: name().trim().is_empty(), {t("work.customers.save")} }
                if initial.is_some() {
                    button { class: GHOST, r#type: "button", onclick: move |_| oncancel.call(()), {t("work.customers.cancel")} }
                }
            }
            Failure { text: error() }
        }
    }
}

/// An item's customers, in its panel: each with a way to unlink it, and a
/// list to link another.
#[component]
pub fn ItemCustomers(item: WorkItem, onsaved: EventHandler<WorkItem>) -> Element {
    let host = use_host();
    let version = use_signal(|| 0u32);
    let customers = use_customers(version);
    let mut error = use_signal(|| None::<String>);
    let all = match customers() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    let path = format!("/api/work-items/{}/customers", encode(&item.id));
    let item_path = format!("/api/work-items/{}", encode(&item.id));

    let refresh_host = host.clone();
    let refresh_path = item_path.clone();
    let refresh = move || {
        let host = refresh_host.clone();
        let path = refresh_path.clone();
        async move {
            if let Ok(saved) = host.get::<WorkItem>(&path).await {
                onsaved.call(saved);
            }
        }
    };

    let link_host = host.clone();
    let link_path = path.clone();
    let link_refresh = refresh.clone();
    let link = move |e: FormEvent| {
        let customer_id = e.value();
        if customer_id.is_empty() {
            return;
        }
        let host = link_host.clone();
        let path = link_path.clone();
        let refresh = link_refresh.clone();
        error.set(None);
        spawn(async move {
            let body = LinkCustomerRequest { customer_id };
            match host.post::<_, Vec<Customer>>(&path, &body).await {
                Ok(_) => refresh().await,
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let unlink_host = host.clone();
    let unlink_path = path.clone();
    let unlink = move |customer: String| {
        let host = unlink_host.clone();
        let path = format!("{unlink_path}/{}", encode(&customer));
        let refresh = refresh.clone();
        error.set(None);
        spawn(async move {
            match host.delete_json::<Vec<Customer>>(&path).await {
                Ok(_) => refresh().await,
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let mine = linked(&item.customer_ids, &all);
    let others = unlinked(&item.customer_ids, &all);
    rsx! {
        div { class: "flex flex-col gap-2", "data-block": "customers",
            span { class: "text-sm", {t("work.customers.title")} }
            if mine.is_empty() {
                p { class: SMALL, {t("work.customers.noneLinked")} }
            } else {
                div { class: "flex flex-wrap gap-1",
                    for customer in mine {
                        span { key: "{customer.id}", class: CHIP, "data-linked": "{customer.id}",
                            "{customer.name}"
                            button {
                                class: "rounded-full hover:bg-muted",
                                r#type: "button",
                                "aria-label": tf("work.customers.unlink", &[("name", &customer.name)]),
                                onclick: {
                                    let id = customer.id.clone();
                                    let mut unlink = unlink.clone();
                                    move |_| unlink(id.clone())
                                },
                                Icon { icon: IconType::X, class: "size-3" }
                            }
                        }
                    }
                }
            }
            if !others.is_empty() {
                label {
                    span { class: "sr-only", {t("work.customers.link")} }
                    select {
                        class: INPUT,
                        "data-action": "link-customer",
                        onchange: link,
                        option { value: "", selected: true, {t("work.customers.link")} }
                        for customer in others {
                            option { key: "{customer.id}", value: "{customer.id}", {customer.name.clone()} }
                        }
                    }
                }
            } else if all.is_empty() {
                p { class: SMALL, {t("work.customers.addFirst")} }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customer(id: &str, name: &str, items: u32) -> Customer {
        Customer {
            id: id.into(),
            name: name.into(),
            email: format!("{id}@example.com"),
            company: "Acme".into(),
            notes: String::new(),
            item_count: items,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn an_item_lists_its_customers_in_order_and_offers_the_rest() {
        let all = vec![
            customer("a", "Ada", 0),
            customer("b", "Bob", 0),
            customer("c", "Cy", 0),
        ];
        let ids = vec!["c".to_owned(), "gone".to_owned(), "a".to_owned()];
        let mine: Vec<_> = linked(&ids, &all).into_iter().map(|c| c.name).collect();
        assert_eq!(mine, ["Cy", "Ada"]);
        let rest: Vec<_> = unlinked(&ids, &all).into_iter().map(|c| c.name).collect();
        assert_eq!(rest, ["Bob"]);
    }

    #[test]
    fn a_customer_card_shows_who_they_are_and_their_items() {
        #[component]
        fn Card() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! {
                CustomerCard {
                    customer: customer("a", "Ada", 3),
                    onedit: |_| {},
                    onchanged: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Card);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-customer=\"a\""), "{html}");
        assert!(html.contains("Acme · a@example.com"), "{html}");
        assert!(html.contains("3 work items"), "{html}");
    }
}
