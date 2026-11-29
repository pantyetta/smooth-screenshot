//! Smooth Screenshot: a macOS Cmd+Shift+4 style screenshot tool for Windows.
//!
//! Ctrl+Shift+4 (resident) or launching with `--once` -> screen freezes ->
//! Space cycles Region / Window / Screen -> click or drag.
//! The result is copied to the clipboard and saved as PNG under Pictures\Screenshots.

pub mod app;
pub mod capture;
pub mod geometry;
pub mod image_buf;
pub mod logger;
pub mod output;
pub mod overlay;
pub mod win;

use anyhow::Result;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

/// Call once at process start. Per-Monitor V2 DPI awareness makes every
/// coordinate we deal with a physical pixel.
pub fn init_process() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    Ok(())
}
