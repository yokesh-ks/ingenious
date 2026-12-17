//! Starts the app; everything else is in the library.

fn main() {
    platform::prepare();
    dioxus::launch(ingenious_ui::app::App);
}
