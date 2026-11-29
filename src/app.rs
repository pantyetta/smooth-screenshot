//! The application. Two ways to run (see [`Options`]):
//!
//! - resident (default): tray icon + Ctrl+Shift+4 hotkey, captures repeatedly
//! - `--once`          : freezes the screen right away, captures once and exits;
//!                       meant to be bound to a shortcut in a launcher tool
//!
//! Modules:
//! - `state`           : app state shared by the window procedures (UI thread only)
//! - `flow`            : freeze screen -> select -> capture -> save
//! - `overlay_window`  : full-screen selection window and its input handling
//! - `main_window`     : hidden window receiving hotkey / tray / menu messages (resident)
//! - `hotkey`, `tray`  : registration helpers (resident)
//! - `single_instance` : one resident instance / one one-shot capture at a time
//! - `options`         : command-line arguments

mod flow;
mod hotkey;
mod main_window;
mod options;
mod overlay_window;
mod single_instance;
mod state;
mod tray;

pub use options::Options;

use std::time::Instant;

use anyhow::{Context, Result};
use log::{debug, info};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};

use crate::capture::Capturer;
use crate::{output, win};
use state::App;

/// Runs until the user quits (resident) or the capture is done (`--once`).
pub fn run(options: Options) -> Result<()> {
    let launched = Instant::now();
    info!("launched with {options:?}");
    let Some(_instance) = single_instance::acquire(options.once) else {
        info!("another instance is already running; exiting");
        return Ok(());
    };

    crate::init_process()?;
    let capturer = Capturer::new().context("failed to initialize Direct3D / WGC")?;
    for (i, m) in win::monitors().iter().enumerate() {
        debug!(
            "monitor {i}: {:?}{}",
            m.rect,
            if m.primary { " (primary)" } else { "" }
        );
    }
    let overlay_hwnd = overlay_window::create()?;

    if options.once {
        state::install(App {
            capturer,
            overlay_hwnd,
            session: None,
            taskbar_created: 0,
            initial_mode: options.mode,
            exit_after_capture: true,
        });
        flow::start("launch", launched)?;
    } else {
        let main_hwnd = main_window::create()?;
        hotkey::register(main_hwnd)?;
        state::install(App {
            capturer,
            overlay_hwnd,
            session: None,
            taskbar_created: tray::taskbar_created_message(),
            initial_mode: options.mode,
            exit_after_capture: false,
        });
        tray::add(main_hwnd);
        info!(
            "resident; saving to {}",
            output::screenshots_dir().display()
        );
    }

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
