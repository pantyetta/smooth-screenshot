//! The capture flow: freeze the screen -> user selects -> capture -> save.

use std::time::Instant;

use anyhow::Result;
use log::{debug, error, info, warn};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

use super::overlay_window;
use super::state::{App, with_app};
use crate::capture::capture_desktop;
use crate::geometry::Rect;
use crate::image_buf::Image;
use crate::overlay::{Selection, Session};
use crate::{output, win};

/// Window classes that are never selectable in window mode (desktop background)
const IGNORED_CLASSES: &[&str] = &["Progman", "WorkerW"];

/// Freezes the screen and opens the overlay. `trigger` is only used for logging.
pub fn start(trigger: &str) {
    let t = Instant::now();
    let opened = with_app(|app| {
        if app.session.is_some() {
            debug!("capture requested via {trigger} while overlay is open; ignored");
            return None;
        }
        Some(open_session(app).map(|(virt, n)| (app.overlay_hwnd, virt, n)))
    })
    .flatten();

    match opened {
        Some(Ok((overlay, virt, window_count))) => {
            info!(
                "screen frozen via {trigger} in {}ms ({}x{}, {window_count} selectable windows)",
                t.elapsed().as_millis(),
                virt.w,
                virt.h
            );
            overlay_window::show(overlay, virt);
        }
        Some(Err(e)) => error!("failed to freeze screen: {e:#}"),
        None => {}
    }
}

/// Snapshots window layout and screen contents, and stores a new session.
/// Returns the virtual screen rect and the number of selectable windows.
fn open_session(app: &mut App) -> Result<(Rect, usize)> {
    let windows: Vec<_> = win::windows()
        .into_iter()
        .filter(|w| !IGNORED_CLASSES.contains(&w.class.as_str()))
        .collect();
    let monitors = win::monitors();
    let (frozen, virt) = capture_desktop(&app.capturer)?;
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt)? };

    let to_client = |r: Rect| r.offset(-virt.x, -virt.y);
    app.session = Some(Session::new(
        frozen,
        monitors.iter().map(|m| to_client(m.rect)).collect(),
        windows.iter().map(|w| (w.hwnd, to_client(w.rect))).collect(),
        (pt.x - virt.x, pt.y - virt.y),
    ));
    Ok((virt, windows.len()))
}

/// Closes the overlay. `Err(reason)` cancels, `Ok(selection)` produces a screenshot.
pub fn finish(result: Result<Selection, &str>) {
    let Some((session, overlay, main_hwnd)) =
        with_app(|a| a.session.take().map(|s| (s, a.overlay_hwnd, a.main_hwnd))).flatten()
    else {
        return;
    };
    overlay_window::hide(overlay);

    let selection = match result {
        Ok(s) => s,
        Err(reason) => {
            info!("cancelled ({reason})");
            return;
        }
    };

    let t = Instant::now();
    let img = render_selection(&session, selection);
    drop(session);

    match output::save_and_copy(&img, main_hwnd) {
        Ok(path) => info!(
            "saved {}x{} in {}ms -> {}",
            img.width,
            img.height,
            t.elapsed().as_millis(),
            path.display()
        ),
        Err(e) => error!("failed to save screenshot: {e:#}"),
    }
}

fn render_selection(session: &Session, selection: Selection) -> Image {
    let crop = |r: Rect| session.frozen.crop(r.x, r.y, r.w as u32, r.h as u32);
    match selection {
        Selection::Crop(r) => {
            info!("selected {:?} area {}x{} at ({}, {})", session.mode, r.w, r.h, r.x, r.y);
            crop(r)
        }
        Selection::Window(hwnd, r) => {
            let w = win::window_info(hwnd);
            info!("selected window {:?} [{}] hwnd=0x{:x}", w.title, w.class, hwnd.0 as usize);
            match with_app(|a| a.capturer.capture_window(hwnd)) {
                Some(Ok(img)) => img,
                Some(Err(e)) => {
                    warn!("WGC window capture failed, cropping frozen image instead: {e:#}");
                    crop(r)
                }
                None => {
                    warn!("app state busy, cropping frozen image instead");
                    crop(r)
                }
            }
        }
    }
}
