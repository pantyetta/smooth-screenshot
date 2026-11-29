use std::path::PathBuf;

use windows::{
    Win32::System::Com::CoTaskMemFree,
    Win32::System::SystemInformation::GetLocalTime,
    Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
};

/// Save location: Pictures\Screenshots (same folder the built-in Snipping Tool uses)
pub fn screenshots_dir() -> PathBuf {
    let pictures = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)
            .ok()
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                PathBuf::from(s)
            })
    };
    pictures
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Pictures")
        })
        .join("Screenshots")
}

/// `Screenshot YYYY-MM-DD HHMMSS.png`, with ` (n)` appended if it already exists
pub fn new_screenshot_path() -> PathBuf {
    let t = unsafe { GetLocalTime() };
    let base = format!(
        "Screenshot {:04}-{:02}-{:02} {:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let dir = screenshots_dir();
    let mut path = dir.join(format!("{base}.png"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} ({n}).png"));
        n += 1;
    }
    path
}
