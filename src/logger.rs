//! Minimal file logger.
//!
//! Writes to `%LOCALAPPDATA%\SmoothScreenshot\smooth-screenshot.log` and mirrors
//! every line to stderr (visible when running the debug build from a console).
//! The file is rotated to `smooth-screenshot.old.log` once it exceeds 1 MiB.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MAX_SIZE: u64 = 1024 * 1024;

struct Logger {
    file: Mutex<Option<File>>,
    level: LevelFilter,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let t = unsafe { GetLocalTime() };
        let line = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {:<5} {}\n",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds,
            record.level(),
            record.args()
        );
        eprint!("{line}");
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.flush();
            }
        }
    }
}

pub fn log_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("SmoothScreenshot")
}

pub fn log_path() -> PathBuf {
    log_dir().join("smooth-screenshot.log")
}

/// Installs the logger and a panic hook that records panics to the log.
pub fn init() {
    let path = log_path();
    let _ = std::fs::create_dir_all(log_dir());
    if std::fs::metadata(&path)
        .map(|m| m.len() > MAX_SIZE)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&path, log_dir().join("smooth-screenshot.old.log"));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();

    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    let logger = Box::leak(Box::new(Logger {
        file: Mutex::new(file),
        level,
    }));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(level);
    }

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        default_hook(info);
    }));

    if log::log_enabled!(Level::Info) {
        log::info!(
            "---- smooth-screenshot {} started ----",
            env!("CARGO_PKG_VERSION")
        );
    }
}
