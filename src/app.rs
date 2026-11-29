//! The resident application: a hidden main window that owns the tray icon and
//! the global hotkey, plus the overlay window used while selecting.
//!
//! - `state`          : app state shared by the window procedures (UI thread only)
//! - `main_window`    : hidden window receiving hotkey / tray / menu messages
//! - `overlay_window` : full-screen selection window and its input handling
//! - `flow`           : freeze screen -> select -> capture -> save
//! - `hotkey`, `tray` : registration helpers

mod flow;
mod hotkey;
mod main_window;
mod overlay_window;
mod state;
mod tray;

use anyhow::{Context, Result};
use log::info;
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};

use crate::capture::Capturer;
use crate::{output, win};
use state::App;

/// Initializes everything and runs the message loop until the app quits.
pub fn run() -> Result<()> {
    crate::init_process()?;
    let capturer = Capturer::new().context("failed to initialize Direct3D / WGC")?;

    for (i, m) in win::monitors().iter().enumerate() {
        info!("monitor {i}: {:?}{}", m.rect, if m.primary { " (primary)" } else { "" });
    }

    let main_hwnd = main_window::create()?;
    let overlay_hwnd = overlay_window::create()?;
    hotkey::register(main_hwnd)?;

    state::install(App {
        capturer,
        main_hwnd,
        overlay_hwnd,
        session: None,
        taskbar_created: tray::taskbar_created_message(),
    });
    tray::add(main_hwnd);
    info!("ready; saving to {}", output::screenshots_dir().display());

    message_loop();
    Ok(())
}

fn message_loop() {
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
