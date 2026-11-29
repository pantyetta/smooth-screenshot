//! Screen capture.
//!
//! - [`Capturer`]: Windows.Graphics.Capture (WGC) for monitors and single windows
//! - [`capture_desktop`]: every monitor composited into one virtual-screen image
//! - [`gdi`]: legacy GDI path, kept only for comparison in `capture-test`

mod desktop;
pub mod gdi;
mod wgc;

pub use desktop::capture_desktop;
pub use wgc::Capturer;
