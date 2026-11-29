//! The selection overlay shown on top of the frozen screen.
//!
//! All coordinates are overlay client coordinates
//! (= virtual screen coordinates - virtual screen top-left).
//! This module only holds state and draws; window plumbing lives in `app`.

mod render;

use windows::Win32::{Foundation::HWND, Graphics::Gdi::HDC};

use crate::geometry::Rect;
use crate::image_buf::Image;
use render::Renderer;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Region,
    Window,
    Screen,
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Mode::Region => Mode::Window,
            Mode::Window => Mode::Screen,
            Mode::Screen => Mode::Region,
        }
    }
}

pub enum Selection {
    /// Crop from the frozen image
    Crop(Rect),
    /// Capture the window itself via WGC (falls back to cropping Rect on failure)
    Window(HWND, Rect),
}

/// Result of pressing the left mouse button
pub enum Down {
    Dragging,
    Select(Selection),
    Nothing,
}

pub struct Session {
    pub frozen: Image,
    pub mode: Mode,
    bounds: Rect,
    monitors: Vec<Rect>,
    windows: Vec<(HWND, Rect)>,
    cursor: (i32, i32),
    drag: Option<(i32, i32)>,
    renderer: Renderer,
}

impl Session {
    /// `monitors`, `windows` (front to back) and `cursor` are in client coordinates.
    pub fn new(
        mode: Mode,
        frozen: Image,
        monitors: Vec<Rect>,
        windows: Vec<(HWND, Rect)>,
        cursor: (i32, i32),
    ) -> Self {
        let bounds = Rect {
            x: 0,
            y: 0,
            w: frozen.width as i32,
            h: frozen.height as i32,
        };
        let renderer = Renderer::new(&frozen);
        Session {
            frozen,
            mode,
            bounds,
            monitors,
            windows,
            cursor,
            drag: None,
            renderer,
        }
    }

    pub fn set_cursor(&mut self, x: i32, y: i32) {
        self.cursor = (x, y);
    }

    /// Switches to the next mode (ignored while dragging). Returns the current mode.
    pub fn cycle_mode(&mut self) -> Mode {
        if self.drag.is_none() {
            self.mode = self.mode.next();
        }
        self.mode
    }

    pub fn on_down(&mut self, x: i32, y: i32) -> Down {
        self.cursor = (x, y);
        match self.mode {
            Mode::Region => {
                self.drag = Some((x, y));
                Down::Dragging
            }
            Mode::Window => match self.hovered_window() {
                Some((hwnd, r)) => Down::Select(Selection::Window(hwnd, r.intersect(&self.bounds))),
                None => Down::Nothing,
            },
            Mode::Screen => match self.hovered_monitor() {
                Some(r) => Down::Select(Selection::Crop(r)),
                None => Down::Nothing,
            },
        }
    }

    /// Ends a region drag. None if no drag was active or it was too small.
    pub fn on_up(&mut self, x: i32, y: i32) -> Option<Selection> {
        self.cursor = (x, y);
        let start = self.drag.take()?;
        let r = Rect::from_points(start, (x, y)).intersect(&self.bounds);
        (r.w >= 3 && r.h >= 3).then_some(Selection::Crop(r))
    }

    pub fn paint(&self, hdc: HDC) {
        self.renderer.paint(hdc, self.highlight(), self.mode);
    }

    fn hovered_window(&self) -> Option<(HWND, Rect)> {
        let (x, y) = self.cursor;
        self.windows.iter().find(|(_, r)| r.contains(x, y)).copied()
    }

    fn hovered_monitor(&self) -> Option<Rect> {
        let (x, y) = self.cursor;
        self.monitors.iter().find(|r| r.contains(x, y)).copied()
    }

    /// Area shown undimmed
    fn highlight(&self) -> Option<Rect> {
        match self.mode {
            Mode::Region => self
                .drag
                .map(|start| Rect::from_points(start, self.cursor).intersect(&self.bounds)),
            Mode::Window => self
                .hovered_window()
                .map(|(_, r)| r.intersect(&self.bounds)),
            Mode::Screen => self.hovered_monitor(),
        }
    }
}
