use anyhow::{Context, Result};
use windows::{
    Win32::Foundation::{HANDLE, HWND},
    Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER},
    Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    },
    Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    Win32::System::Ole::CF_DIB,
    core::w,
};

use crate::image_buf::Image;

/// Puts both CF_DIB (understood by most apps; alpha flattened onto white) and
/// "PNG" (keeps alpha for apps that read it) on the clipboard.
pub fn copy_image(img: &Image, png: &[u8], owner: HWND) -> Result<()> {
    unsafe {
        OpenClipboard(Some(owner)).context("OpenClipboard")?;
        let r = (|| -> Result<()> {
            EmptyClipboard()?;
            set_bytes(CF_DIB.0 as u32, &dib_bytes(img))?;
            let png_fmt = RegisterClipboardFormatW(w!("PNG"));
            if png_fmt != 0 {
                set_bytes(png_fmt, png)?;
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        r
    }
}

unsafe fn set_bytes(format: u32, data: &[u8]) -> Result<()> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
        let p = GlobalLock(h) as *mut u8;
        anyhow::ensure!(!p.is_null(), "GlobalLock failed");
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(h);
        // On success the clipboard takes ownership of the memory
        SetClipboardData(format, Some(HANDLE(h.0)))?;
    }
    Ok(())
}

/// BITMAPINFOHEADER + bottom-up BGRX (alpha flattened onto white)
fn dib_bytes(img: &Image) -> Vec<u8> {
    let (w, h) = (img.width as usize, img.height as usize);
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: h as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: (w * h * 4) as u32,
        ..Default::default()
    };
    let mut out = Vec::with_capacity(size_of::<BITMAPINFOHEADER>() + w * h * 4);
    out.extend_from_slice(unsafe {
        std::slice::from_raw_parts(
            &header as *const _ as *const u8,
            size_of::<BITMAPINFOHEADER>(),
        )
    });
    for y in (0..h).rev() {
        for p in img.rgba[y * w * 4..(y + 1) * w * 4].as_chunks::<4>().0 {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            out.extend_from_slice(&[mix(p[2]), mix(p[1]), mix(p[0]), 0]);
        }
    }
    out
}
