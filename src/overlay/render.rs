//! GDI rendering of the overlay: dimmed frozen screen, undimmed highlight, border.

use windows::Win32::{Foundation::COLORREF, Graphics::Gdi::*};

use super::Mode;
use crate::geometry::Rect;
use crate::image_buf::Image;

const DIM: f32 = 0.55;
const ACCENT: COLORREF = COLORREF(0x00F0A030); // 0x00BBGGRR: blue
const WHITE: COLORREF = COLORREF(0x00FFFFFF);

/// GDI memory DC + bitmap
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    /// Creates a DIB section from the image; `scale` < 1.0 darkens it.
    fn from_image(img: &Image, scale: f32) -> Self {
        unsafe {
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: img.width as i32,
                    biHeight: -(img.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)
                .unwrap_or_default();
            if !bits.is_null() {
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, img.rgba.len());
                let k = (scale * 256.0) as u32;
                for (d, s) in dst
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(img.rgba.as_chunks::<4>().0)
                {
                    d[0] = ((s[2] as u32 * k) >> 8) as u8;
                    d[1] = ((s[1] as u32 * k) >> 8) as u8;
                    d[2] = ((s[0] as u32 * k) >> 8) as u8;
                    d[3] = 255;
                }
            }
            let old = SelectObject(dc, bmp.into());
            Surface { dc, bmp, old }
        }
    }

    fn blank(w: i32, h: i32) -> Self {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            ReleaseDC(None, screen);
            let old = SelectObject(dc, bmp.into());
            Surface { dc, bmp, old }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Renderer {
    size: (i32, i32),
    bright: Surface,
    dim: Surface,
    /// Back buffer to avoid flicker
    back: Surface,
}

impl Renderer {
    pub fn new(frozen: &Image) -> Self {
        let size = (frozen.width as i32, frozen.height as i32);
        Renderer {
            size,
            bright: Surface::from_image(frozen, 1.0),
            dim: Surface::from_image(frozen, DIM),
            back: Surface::blank(size.0, size.1),
        }
    }

    pub fn paint(&self, hdc: HDC, highlight: Option<Rect>, mode: Mode) {
        let (w, h) = self.size;
        let back = self.back.dc;
        unsafe {
            let _ = BitBlt(back, 0, 0, w, h, Some(self.dim.dc), 0, 0, SRCCOPY);
            if let Some(r) = highlight {
                let _ = BitBlt(
                    back,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    Some(self.bright.dc),
                    r.x,
                    r.y,
                    SRCCOPY,
                );
                draw_border(back, r, mode);
            }
            let _ = BitBlt(hdc, 0, 0, w, h, Some(back), 0, 0, SRCCOPY);
        }
    }
}

/// Region: thin white border outside so it never covers the selection.
/// Window/Screen: thick accent border inside so it stays visible at screen edges.
fn draw_border(dc: HDC, r: Rect, mode: Mode) {
    let (color, thickness, outside) = match mode {
        Mode::Region => (WHITE, 1, true),
        Mode::Window | Mode::Screen => (ACCENT, 3, false),
    };
    unsafe {
        let brush = CreateSolidBrush(color);
        for i in 0..thickness {
            let d = if outside { i + 1 } else { -i };
            FrameRect(dc, &r.inflate(d).to_win(), brush);
        }
        let _ = DeleteObject(brush.into());
    }
}
