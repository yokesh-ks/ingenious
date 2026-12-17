//! Starts the app; everything else is in the library.

fn main() {
    platform::prepare();
    // The desktop app starts its own host when none answers yet; the
    // socket reconnects until it does.
    #[cfg(feature = "desktop")]
    ingenious_ui::host::local::ensure_in_background(ingenious_ui::host::host_base());
    ingenious_ui::capabilities::launcher().launch(ingenious_ui::app::App);
}
