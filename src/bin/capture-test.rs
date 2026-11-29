//! CLI for checking each capture method.
//!
//!   cargo run --bin capture-test -- list                    list visible windows
//!   cargo run --bin capture-test -- full                    full screen (all monitors)
//!   cargo run --bin capture-test -- window <hwnd|title>     single window (WGC vs GDI)
//!   cargo run --bin capture-test -- cursor [sec]            window under the cursor after N seconds
//!   cargo run --bin capture-test -- region <x> <y> <w> <h>  region (virtual screen, physical px)
//!
//! Output PNGs are written to ./captures/.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use smooth_screenshot::capture::{Capturer, capture_desktop, gdi};
use smooth_screenshot::image_buf::Image;
use smooth_screenshot::win::{self, WindowInfo};

fn out(name: &str) -> PathBuf {
    PathBuf::from("captures").join(name)
}

fn report(label: &str, img: &Image, path: &Path, elapsed: Duration) -> Result<()> {
    img.save_png(path)?;
    println!(
        "  {label:<22} {:>5}x{:<5} black {:>5.1}%  {:>4}ms  -> {}",
        img.width,
        img.height,
        img.black_ratio() * 100.0,
        elapsed.as_millis(),
        path.display()
    );
    Ok(())
}

fn capture_window_all_methods(cap: &Capturer, w: &WindowInfo) -> Result<()> {
    println!(
        "window: {:?} [{}] hwnd=0x{:x} rect={:?}",
        w.title, w.class, w.hwnd.0 as usize, w.rect
    );

    let t = Instant::now();
    match cap.capture_window(w.hwnd) {
        Ok(img) => report("WGC", &img, &out("window_wgc.png"), t.elapsed())?,
        Err(e) => println!("  WGC failed: {e:#}"),
    }
    let t = Instant::now();
    match gdi::print_window(w.hwnd, gdi::PW_DEFAULT) {
        Ok(img) => report("GDI PrintWindow", &img, &out("window_gdi.png"), t.elapsed())?,
        Err(e) => println!("  GDI failed: {e:#}"),
    }
    let t = Instant::now();
    match gdi::print_window(w.hwnd, gdi::PW_RENDERFULLCONTENT) {
        Ok(img) => report(
            "GDI PW_RENDERFULLCONT",
            &img,
            &out("window_gdi_full.png"),
            t.elapsed(),
        )?,
        Err(e) => println!("  GDI(full) failed: {e:#}"),
    }
    Ok(())
}

fn main() -> Result<()> {
    smooth_screenshot::init_process()?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("help") {
        "list" => {
            for w in win::windows() {
                println!(
                    "0x{:<10x} {:>5},{:<5} {:>5}x{:<5} [{}] {}",
                    w.hwnd.0 as usize, w.rect.x, w.rect.y, w.rect.w, w.rect.h, w.class, w.title
                );
            }
        }
        "full" => {
            let cap = Capturer::new()?;
            for (i, m) in win::monitors().iter().enumerate() {
                let t = Instant::now();
                let img = cap.capture_monitor(m.handle)?;
                println!("    rect {:?}", m.rect);
                let label = format!("monitor {i}{}", if m.primary { " (primary)" } else { "" });
                report(&label, &img, &out(&format!("monitor_{i}.png")), t.elapsed())?;
            }
            let t = Instant::now();
            let (img, virt) = capture_desktop(&cap)?;
            println!("    virtual screen {virt:?}");
            report("full (composited)", &img, &out("full.png"), t.elapsed())?;
        }
        "window" => {
            let q = args.get(1).context("usage: window <hwnd|title>")?;
            let cap = Capturer::new()?;
            capture_window_all_methods(&cap, &win::find_window(q)?)?;
        }
        "cursor" => {
            let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3);
            println!("Capturing the window under the cursor in {secs}s...");
            std::thread::sleep(Duration::from_secs(secs));
            let cap = Capturer::new()?;
            capture_window_all_methods(&cap, &win::window_under_cursor()?)?;
        }
        "region" => {
            let n: Vec<i32> = args[1..]
                .iter()
                .map(|s| s.parse())
                .collect::<Result<_, _>>()
                .context("usage: region <x> <y> <w> <h>")?;
            let [x, y, w, h] = n[..] else {
                bail!("usage: region <x> <y> <w> <h>")
            };
            let cap = Capturer::new()?;
            let t = Instant::now();
            let (full, virt) = capture_desktop(&cap)?;
            let img = full.crop(x - virt.x, y - virt.y, w as u32, h as u32);
            report("region", &img, &out("region.png"), t.elapsed())?;
        }
        _ => println!("usage: capture-test <list|full|window <q>|cursor [sec]|region x y w h>"),
    }
    Ok(())
}
