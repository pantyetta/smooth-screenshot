//! Enumeration of monitors and top-level windows.

mod monitor;
mod window;

pub use monitor::{MonitorInfo, monitors};
pub use window::{WindowInfo, find_window, window_info, window_under_cursor, windows};
