//! App state. Window procedures are plain `extern "system"` functions, so the
//! state lives in a thread-local on the UI thread.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;

use crate::capture::Capturer;
use crate::overlay::{Mode, Session};

pub struct App {
    pub capturer: Capturer,
    pub overlay_hwnd: HWND,
    /// Present while the overlay is open
    pub session: Option<Session>,
    /// Broadcast message sent when Explorer (and thus the taskbar) restarts
    pub taskbar_created: u32,
    /// Mode the overlay opens in
    pub initial_mode: Mode,
    /// Quit after one capture (`--once`)
    pub exit_after_capture: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn install(app: App) {
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Runs `f` with the app state. Returns None if the state is already borrowed
/// (a window message re-entered while we were inside `with_app`) or not
/// installed yet.
///
/// Never call Win32 functions that send messages synchronously (ShowWindow,
/// SetCapture, ...) inside `f`; do that after the borrow ends.
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut a| a.as_mut().map(f))
    })
}

/// Convenience: runs `f` with the open session, if any.
pub fn with_session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    with_app(|a| a.session.as_mut().map(f)).flatten()
}
