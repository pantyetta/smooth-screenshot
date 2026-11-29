//! Notification area icon and its context menu.

use log::{info, warn};
use windows::{
    Win32::Foundation::{HWND, LPARAM, POINT, WPARAM},
    Win32::UI::Shell::*,
    Win32::UI::WindowsAndMessaging::*,
    core::{HSTRING, PCWSTR, w},
};

use super::flow;
use crate::{logger, output};

/// Callback message the shell sends to the main window for icon events
pub const WM_TRAY: u32 = WM_APP + 1;

const ID_CAPTURE: usize = 1;
const ID_OPEN_FOLDER: usize = 2;
const ID_OPEN_LOG: usize = 3;
const ID_QUIT: usize = 4;

pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
        ..Default::default()
    };
    let tip: Vec<u16> = "Smooth Screenshot (Ctrl+Shift+4)".encode_utf16().collect();
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    nid
}

pub fn add(hwnd: HWND) {
    if unsafe { Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd)) }.as_bool() {
        info!("tray icon added");
    } else {
        warn!("failed to add tray icon");
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
    }
}

/// Handles WM_TRAY (mouse events on the icon)
pub fn on_notify(hwnd: HWND, lparam: LPARAM) {
    match (lparam.0 as u32) & 0xFFFF {
        WM_LBUTTONUP => flow::trigger("tray click"),
        WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
        _ => {}
    }
}

/// Handles WM_COMMAND from the context menu
pub fn on_command(hwnd: HWND, wparam: WPARAM) {
    match wparam.0 & 0xFFFF {
        ID_CAPTURE => flow::trigger("tray menu"),
        ID_OPEN_FOLDER => {
            let dir = output::screenshots_dir();
            let _ = std::fs::create_dir_all(&dir);
            shell_open(&dir);
        }
        ID_OPEN_LOG => shell_open(&logger::log_path()),
        ID_QUIT => {
            info!("quit requested from tray menu");
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        _ => {}
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            ID_CAPTURE,
            w!("Take Screenshot\tCtrl+Shift+4"),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            ID_OPEN_FOLDER,
            w!("Open Screenshots Folder"),
        );
        let _ = AppendMenuW(menu, MF_STRING, ID_OPEN_LOG, w!("Open Log"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Quit"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // Required so the menu closes when clicking elsewhere
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

fn shell_open(path: &std::path::Path) {
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value <= 32 on failure
    if r.0 as usize <= 32 {
        warn!("failed to open {} (code {})", path.display(), r.0 as usize);
    }
}
