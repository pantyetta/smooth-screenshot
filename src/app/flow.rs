//! The capture flow: freeze the screen -> user selects -> capture -> save.

use std::time::Instant;

use anyhow::{Context, Result};
use log::{debug, error, info, warn};
use windows::Win32::{
    Foundation::POINT,
    UI::WindowsAndMessaging::{GetCursorPos, PostQuitMessage},
};

use super::overlay_window;
use super::state::{App, with_app};
use crate::capture::capture_desktop;
use crate::geometry::Rect;
use crate::image_buf::Image;
use crate::overlay::{Selection, Session};
use crate::{output, win};

/// Window classes that are never selectable in window mode (desktop background)
const IGNORED_CLASSES: &[&str] = &["Progman", "WorkerW"];

/// Starts a capture from a UI event (hotkey, tray), logging any failure.
pub fn trigger(trigger: &str) {
    if let Err(e) = start(trigger, Instant::now()) {
        error!("{e:#}");
    }
}

/// Freezes the screen and opens the overlay. `since` is when the request
/// happened; it is only used to log the freeze latency.
pub fn start(trigger: &str, since: Instant) -> Result<()> {
    let opened = with_app(|app| {
        if app.session.is_some() {
            return None;
        }
        Some(open_session(app).map(|(virt, n)| (app.overlay_hwnd, virt, n)))
    })
    .context("app state unavailable")?;

    let Some(opened) = opened else {
        debug!("capture requested via {trigger} while overlay is open; ignored");
        return Ok(());
    };
    let (overlay, virt, window_count) = opened.context("failed to freeze screen")?;
    info!(
        "screen frozen via {trigger} in {}ms ({}x{}, {window_count} selectable windows)",
        since.elapsed().as_millis(),
        virt.w,
        virt.h
    );
    overlay_window::show(overlay, virt);
    Ok(())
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
        app.initial_mode,
        frozen,
        monitors.iter().map(|m| to_client(m.rect)).collect(),
        windows
            .iter()
            .map(|w| (w.hwnd, to_client(w.rect)))
            .collect(),
        (pt.x - virt.x, pt.y - virt.y),
    ));
    Ok((virt, windows.len()))
}

/// Closes the overlay. `Err(reason)` cancels, `Ok(selection)` produces a
/// screenshot. With `--once` the app quits afterwards.
pub fn finish(result: Result<Selection, &str>) {
    let Some((session, overlay, exit)) = with_app(|a| {
        a.session
            .take()
            .map(|s| (s, a.overlay_hwnd, a.exit_after_capture))
    })
    .flatten() else {
        return;
    };
    overlay_window::hide(overlay);

    match result {
        Ok(selection) => {
            let t = Instant::now();
            let img = render_selection(&session, selection);
            drop(session);
            match output::save_and_copy(&img, overlay) {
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
        Err(reason) => info!("cancelled ({reason})"),
    }

    if exit {
        unsafe { PostQuitMessage(0) };
    }
}

fn render_selection(session: &Session, selection: Selection) -> Image {
    let crop = |r: Rect| session.frozen.crop(r.x, r.y, r.w as u32, r.h as u32);
    match selection {
        Selection::Crop(r) => {
            info!(
                "selected {:?} area {}x{} at ({}, {})",
                session.mode, r.w, r.h, r.x, r.y
            );
            crop(r)
        }
        Selection::Window(hwnd, r) => {
            let w = win::window_info(hwnd);
            info!(
                "selected window {:?} [{}] hwnd=0x{:x}",
                w.title, w.class, hwnd.0 as usize
            );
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
