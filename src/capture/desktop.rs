use anyhow::{Context, Result};

use super::Capturer;
use crate::geometry::Rect;
use crate::image_buf::Image;
use crate::win;

/// Captures every monitor and composites them into one image of the virtual screen.
/// The returned Rect is the virtual screen bounds (image (0,0) is its top-left).
pub fn capture_desktop(cap: &Capturer) -> Result<(Image, Rect)> {
    let mons = win::monitors();
    anyhow::ensure!(!mons.is_empty(), "no monitors found");
    let virt = Rect::union(mons.iter().map(|m| m.rect));
    let mut canvas = Image::new(virt.w as u32, virt.h as u32);
    for (i, m) in mons.iter().enumerate() {
        let img = cap
            .capture_monitor(m.handle)
            .with_context(|| format!("monitor {i}"))?;
        canvas.blit(&img, m.rect.x - virt.x, m.rect.y - virt.y);
    }
    Ok((canvas, virt))
}
