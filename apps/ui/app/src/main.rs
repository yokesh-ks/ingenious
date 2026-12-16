//! The Ingenious desktop and web app: one Dioxus crate that `dx` builds as
//! WebAssembly for the browser and as a native webview for the desktop
//! (PRD §5.1, ADR 0025).

mod app;
mod host;

fn main() {
    dioxus::launch(app::App);
}
