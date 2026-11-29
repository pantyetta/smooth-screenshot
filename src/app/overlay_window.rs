//! Full-screen, topmost window that displays the overlay and forwards input
//! to the current [`Session`](crate::overlay::Session).

use anyhow::Result;
use log::{debug, warn};
use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::GetModuleHandleW,
    Win32::UI::Input::KeyboardAndMouse::*, Win32::UI::WindowsAndMessaging::*, core::w,
};

use super::flow;
use super::state::with_session;
use crate::geometry::Rect;
use crate::overlay::{Down, Mode};

pub fn create() -> Result<HWND> {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("SmoothScreenshotOverlay");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            ..Default::default()
        });
        // WS_EX_TOOLWINDOW keeps it out of the taskbar, Alt+Tab and tiling WMs
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!("Smooth Screenshot Overlay"),
            WS_POPUP,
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

/// Covers `virt` (virtual screen coordinates), paints immediately and takes focus.
/// Must be called outside `with_app`: these calls send messages synchronously.
pub fn show(hwnd: HWND, virt: Rect) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            virt.x,
            virt.y,
            virt.w,
            virt.h,
            SWP_SHOWWINDOW,
        );
        let _ = UpdateWindow(hwnd);
        if !take_foreground(hwnd) {
            warn!("could not take foreground; keyboard input may not reach the overlay");
        }
        let _ = SetFocus(Some(hwnd));
    }
}

/// Launchers usually pass their foreground right on to the process they start,
/// but not always. Windows lets a process take the foreground after it has
/// received input, so on failure we tap Alt and try again.
fn take_foreground(hwnd: HWND) -> bool {
    unsafe {
        if SetForegroundWindow(hwnd).as_bool() {
            return true;
        }
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_MENU,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
        SendInput(&inputs, size_of::<INPUT>() as i32);
        SetForegroundWindow(hwnd).as_bool()
    }
}

pub fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

fn mouse_pos(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

fn redraw(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            let cursor = match with_session(|s| s.mode) {
                Some(Mode::Region) => IDC_CROSS,
                Some(_) => IDC_HAND,
                None => IDC_ARROW,
            };
            unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse_pos(lparam);
            with_session(|s| s.set_cursor(x, y));
            redraw(hwnd);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_pos(lparam);
            match with_session(|s| s.on_down(x, y)) {
                Some(Down::Dragging) => unsafe {
                    SetCapture(hwnd);
                },
                Some(Down::Select(sel)) => flow::finish(Ok(sel)),
                _ => {}
            }
            redraw(hwnd);
        }
        WM_LBUTTONUP => {
            let (x, y) = mouse_pos(lparam);
            unsafe {
                let _ = ReleaseCapture();
            }
            match with_session(|s| s.on_up(x, y)) {
                Some(Some(sel)) => flow::finish(Ok(sel)),
                Some(None) => debug!("drag too small; ignored"),
                None => {}
            }
            redraw(hwnd);
        }
        WM_RBUTTONDOWN => flow::finish(Err("right click")),
        WM_KEYDOWN => match VIRTUAL_KEY(wparam.0 as u16) {
            VK_ESCAPE => flow::finish(Err("escape")),
            VK_SPACE => {
                if let Some(mode) = with_session(|s| s.cycle_mode()) {
                    debug!("mode -> {mode:?}");
                }
                redraw(hwnd);
            }
            _ => {}
        },
        // Cancel when another app takes focus
        WM_ACTIVATEAPP if wparam.0 == 0 => flow::finish(Err("focus lost")),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_session(|s| s.paint(hdc));
            let _ = EndPaint(hwnd, &ps);
        },
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}
