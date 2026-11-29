//! Output of a captured image (PNG file + clipboard)

mod clipboard;
mod paths;

use std::path::PathBuf;

use anyhow::{Context, Result};
use windows::Win32::Foundation::HWND;

use crate::image_buf::Image;

pub use paths::screenshots_dir;

/// Saves the image as PNG and copies it to the clipboard. Returns the saved path.
pub fn save_and_copy(img: &Image, clipboard_owner: HWND) -> Result<PathBuf> {
    let png = img.encode_png()?;
    let path = paths::new_screenshot_path();
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, &png).with_context(|| format!("write {}", path.display()))?;
    clipboard::copy_image(img, &png, clipboard_owner)?;
    Ok(path)
}
