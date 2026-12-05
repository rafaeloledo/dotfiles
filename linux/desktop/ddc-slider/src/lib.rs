//! Shared core for the yorhabar widget and GTK popup.

mod cache;
mod error;
mod panel;
mod theme;
mod util;

pub mod bar;
pub mod ddc;
pub mod popup;

pub use error::{AppError, Result};
