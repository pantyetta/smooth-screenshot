//! For comparison only: legacy GDI PrintWindow. With flags=0 GPU-rendered windows
//! usually come out black; flags=2 (PW_RENDERFULLCONTENT) handles Chrome-like apps
//! but often still fails for games.

use anyhow::{Result, bail};
use windows::{
    Win32::Foundation::{HWND, RECT},
    Win32::Graphics::Gdi::*,
    Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    Win32::UI::WindowsAndMessaging::GetWindowRect,
};

use crate::image_buf::Image;

pub const PW_DEFAULT: u32 = 0;
pub const PW_RENDERFULLCONTENT: u32 = 2;

pub fn print_window(hwnd: HWND, flags: u32) -> Result<Image> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r)? };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        bail!("window has empty size");
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let _ = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(flags));

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);

        for p in buf.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok(Image {
            width: w as u32,
            height: h as u32,
            rgba: buf,
        })
    }
}
