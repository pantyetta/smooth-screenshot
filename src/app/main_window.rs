//! Hidden top-level window that receives hotkey, tray and menu messages.

use anyhow::Result;
use log::info;
use windows::{
    Win32::Foundation::*,
    Win32::System::LibraryLoader::GetModuleHandleW,
    Win32::UI::WindowsAndMessaging::*,
    core::w,
};

use super::state::with_app;
use super::{flow, hotkey, tray};

pub fn create() -> Result<HWND> {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("SmoothScreenshotMain");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Smooth Screenshot"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )?;
        Ok(hwnd)
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY if hotkey::is_ours(wparam) => flow::start("hotkey"),
        tray::WM_TRAY => tray::on_notify(hwnd, lparam),
        WM_COMMAND => tray::on_command(hwnd, wparam),
        WM_DESTROY => {
            tray::remove(hwnd);
            hotkey::unregister(hwnd);
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            // Re-add the tray icon when Explorer restarts
            if msg != 0 && with_app(|a| a.taskbar_created) == Some(msg) {
                info!("explorer restarted; re-adding tray icon");
                tray::add(hwnd);
            }
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
    }
    LRESULT(0)
}
