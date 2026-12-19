//! A dialog that its owner opens and closes, for actions started from a
//! menu: a title, a body and a footer over a dimmed page. Escape and a
//! click outside close it.

use dioxus::prelude::*;

#[component]
pub fn Modal(
    #[props(into)] title: String,
    description: Option<String>,
    onclose: EventHandler<()>,
    footer: Element,
    children: Element,
) -> Element {
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4",
            onclick: move |_| onclose.call(()),
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Escape {
                    event.stop_propagation();
                    onclose.call(());
                }
            },
            div {
                role: "dialog",
                aria_modal: "true",
                aria_label: "{title}",
                class: "flex w-full max-w-md flex-col gap-4 rounded-xl border bg-background p-5 shadow-lg",
                onclick: move |event: MouseEvent| event.stop_propagation(),
                div { class: "flex flex-col gap-1",
                    h2 { class: "text-base font-semibold", "{title}" }
                    if let Some(description) = description {
                        p { class: "text-sm text-muted-foreground", "{description}" }
                    }
                }
                {children}
                div { class: "flex justify-end gap-2", {footer} }
            }
        }
    }
}

/// The classes of a dialog's plain button.
pub const BUTTON: &str = "inline-flex h-8 items-center rounded-md border px-3 text-sm hover:bg-muted disabled:opacity-50";
/// The classes of a dialog's main button.
pub const PRIMARY: &str = "inline-flex h-8 items-center rounded-md bg-primary px-3 text-sm text-primary-foreground hover:bg-primary/90 disabled:opacity-50";
/// The classes of a dialog's destructive button.
pub const DANGER: &str = "inline-flex h-8 items-center rounded-md bg-destructive px-3 text-sm text-white hover:bg-destructive/90 disabled:opacity-50";
/// The classes of a text field.
pub const FIELD: &str = "w-full rounded-md border bg-transparent px-3 py-1.5 text-sm outline-none focus:border-ring focus:ring-3 focus:ring-ring/50";
