//! Command-line options.
//!
//!   smooth-screenshot.exe [--once] [region|window|screen]
//!
//! - no `--once`: stay resident in the tray; Ctrl+Shift+4 starts a capture
//! - `--once`   : capture immediately on launch, then exit (for launcher tools)
//!
//! The mode picks the initial overlay mode (default: region). Space still
//! cycles modes afterwards.

use anyhow::{Result, bail};

use crate::overlay::Mode;

#[derive(Debug)]
pub struct Options {
    pub once: bool,
    pub mode: Mode,
}

impl Options {
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut opts = Options {
            once: false,
            mode: Mode::Region,
        };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--once" | "-1" => opts.once = true,
                "--mode" | "-m" => opts.mode = parse_mode(&args.next().unwrap_or_default())?,
                other => opts.mode = parse_mode(other)?,
            }
        }
        Ok(opts)
    }
}

fn parse_mode(s: &str) -> Result<Mode> {
    Ok(match s.to_ascii_lowercase().as_str() {
        "region" | "r" => Mode::Region,
        "window" | "w" => Mode::Window,
        "screen" | "s" | "full" => Mode::Screen,
        _ => bail!("unknown argument {s:?} (expected --once, region, window or screen)"),
    })
}
