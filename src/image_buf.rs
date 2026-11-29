use anyhow::Result;
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use std::path::Path;

/// RGBA8 image buffer
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    pub fn encode_png(&self) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        PngEncoder::new_with_quality(&mut buf, CompressionType::Fast, FilterType::Adaptive)
            .write_image(
                &self.rgba,
                self.width,
                self.height,
                image::ExtendedColorType::Rgba8,
            )?;
        Ok(buf)
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.encode_png()?)?;
        Ok(())
    }

    /// Copies `src` to (x, y); anything outside `self` is clipped.
    pub fn blit(&mut self, src: &Image, x: i32, y: i32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + src.width as i32).min(self.width as i32);
        let y1 = (y + src.height as i32).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let n = ((x1 - x0) * 4) as usize;
        for dy in y0..y1 {
            let s = (((dy - y) as u32 * src.width + (x0 - x) as u32) * 4) as usize;
            let d = ((dy as u32 * self.width + x0 as u32) * 4) as usize;
            self.rgba[d..d + n].copy_from_slice(&src.rgba[s..s + n]);
        }
    }

    pub fn crop(&self, x: i32, y: i32, w: u32, h: u32) -> Image {
        let mut out = Image::new(w, h);
        out.blit(self, -x, -y);
        out
    }

    /// Fraction of (nearly) black pixels, 0.0..=1.0
    pub fn black_ratio(&self) -> f64 {
        let total = (self.width * self.height) as usize;
        if total == 0 {
            return 1.0;
        }
        let black = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] < 8 && p[1] < 8 && p[2] < 8)
            .count();
        black as f64 / total as f64
    }
}
