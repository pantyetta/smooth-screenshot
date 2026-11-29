// No console window in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use log::{error, info};
use smooth_screenshot::{app, logger};
use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
    core::{HSTRING, w},
};

fn main() {
    logger::init();
    let result = app::Options::from_args(std::env::args().skip(1)).and_then(app::run);
    if let Err(e) = result {
        error!("fatal: {e:#}");
        let msg = HSTRING::from(format!("{e:#}"));
        unsafe { MessageBoxW(None, &msg, w!("Smooth Screenshot"), MB_ICONERROR) };
    }
    info!("exited");
}
