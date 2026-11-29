use anyhow::{Context, Result};
use log::info;
use windows::Win32::{
    Foundation::{HWND, WPARAM},
    UI::Input::KeyboardAndMouse::{
        MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
    },
};

const HOTKEY_ID: i32 = 1;

/// Registers Ctrl+Shift+4; WM_HOTKEY is delivered to `hwnd`.
pub fn register(hwnd: HWND) -> Result<()> {
    unsafe {
        RegisterHotKey(Some(hwnd), HOTKEY_ID, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, '4' as u32)
    }
    .context(
        "could not register Ctrl+Shift+4 (another app is using it, or Smooth Screenshot is already running)",
    )?;
    info!("hotkey Ctrl+Shift+4 registered");
    Ok(())
}

pub fn unregister(hwnd: HWND) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
    }
}

/// Whether a WM_HOTKEY's wParam refers to our hotkey
pub fn is_ours(wparam: WPARAM) -> bool {
    wparam.0 as i32 == HOTKEY_ID
}
