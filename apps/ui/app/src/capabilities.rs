//! The one place the app picks the machine's answers (PRD §5.1): the
//! desktop's native window and dialogs, or the browser's APIs. Views read
//! the [`Platform`] from context; tests provide a fake one instead.

use dioxus::prelude::*;
use platform::Platform;

/// Provide this machine's capabilities to every view, once, at the root.
pub fn use_platform_provider() -> Platform {
    use_context_provider(Platform::current)
}

/// The machine's capabilities, for a view that uses one.
pub fn use_platform() -> Platform {
    use_context()
}
