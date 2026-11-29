use anyhow::{Result, bail};
use windows::{
    Win32::Foundation::{HWND, LPARAM, POINT, RECT},
    Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    Win32::UI::WindowsAndMessaging::*,
    core::BOOL,
};

use crate::geometry::Rect;

pub struct WindowInfo {
    pub hwnd: HWND,
    pub title: String,
    pub class: String,
    /// Visible frame as drawn by DWM (excludes the drop shadow)
    pub rect: Rect,
}

pub fn window_info(hwnd: HWND) -> WindowInfo {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    let title = String::from_utf16_lossy(&buf[..n]);
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    let class = String::from_utf16_lossy(&buf[..n]);
    WindowInfo {
        hwnd,
        title,
        class,
        rect: frame_bounds(hwnd),
    }
}

fn frame_bounds(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    let ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut _ as *mut _,
            size_of::<RECT>() as u32,
        )
    };
    if ok.is_err() {
        let _ = unsafe { GetWindowRect(hwnd, &mut r) };
    }
    r.into()
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let r =
        unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4) };
    r.is_ok() && cloaked != 0
}

/// Visible top-level windows in z-order (front to back)
pub fn windows() -> Vec<WindowInfo> {
    unsafe extern "system" fn cb(hwnd: HWND, data: LPARAM) -> BOOL {
        let list = unsafe { &mut *(data.0 as *mut Vec<WindowInfo>) };
        // Skip click-through windows (e.g. tiling WM borders)
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        let transparent = ex & WS_EX_TRANSPARENT.0 != 0;
        if unsafe { IsWindowVisible(hwnd) }.as_bool() && !is_cloaked(hwnd) && !transparent {
            let info = window_info(hwnd);
            if !info.title.is_empty() && info.rect.w > 0 && info.rect.h > 0 {
                list.push(info);
            }
        }
        true.into()
    }
    let mut list: Vec<WindowInfo> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

/// Finds a window by HWND (decimal or 0x-hex) or case-insensitive title substring
pub fn find_window(query: &str) -> Result<WindowInfo> {
    let parsed = if let Some(hex) = query.strip_prefix("0x") {
        isize::from_str_radix(hex, 16).ok()
    } else {
        query.parse::<isize>().ok()
    };
    if let Some(v) = parsed {
        return Ok(window_info(HWND(v as *mut _)));
    }
    let q = query.to_lowercase();
    match windows()
        .into_iter()
        .find(|w| w.title.to_lowercase().contains(&q))
    {
        Some(w) => Ok(w),
        None => bail!("no visible window matches {query:?}"),
    }
}

/// Top-level window under the mouse cursor
pub fn window_under_cursor() -> Result<WindowInfo> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt)? };
    let hwnd = unsafe { WindowFromPoint(pt) };
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    if root.0.is_null() {
        bail!("no window under cursor");
    }
    Ok(window_info(root))
}
