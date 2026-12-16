//! Components views share. Each takes what it needs from context.

pub mod copy_button;
pub mod diff;
pub mod gallery;
pub mod gallery_agent;
pub mod gallery_demos;
pub mod modal;

pub use copy_button::CopyButton;
pub use gallery::Gallery;
pub mod virtual_list;
