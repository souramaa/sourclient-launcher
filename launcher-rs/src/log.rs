//! The shell's log: `<home>\SourClientData\logs\launcher-shell.log`. Needed because the release exe
//! is a GUI-subsystem binary - its stderr goes nowhere. Rolled to `.1` past 5 MB at startup: a
//! support log must not become a disk-space bug.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static FILE: Mutex<Option<File>> = Mutex::new(None);
static PATH: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
/// Where the shell log stood when Play was pressed (`mark`): the start of the launcher's part of that launch, which
/// `gamelog::combine` copies into the game's latest.log once the game closes.
static MARK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const ROLL_BYTES: u64 = 5 * 1024 * 1024;

pub fn open(home: &Path) {
    let dir = home.join("SourClientData").join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("launcher-shell.log");
    if std::fs::metadata(&path).map(|m| m.len() > ROLL_BYTES).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("launcher-shell.log.1"));
    }
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
        *FILE.lock().unwrap() = Some(file);
        *PATH.lock().unwrap() = Some(path.clone());
        line(&format!("---- shell start, log {}", path.display()));
    }
}

/// One line to stderr AND the file. Unbuffered on purpose: the line before a crash is the one
/// that matters.
pub fn line(text: &str) {
    eprintln!("{text}");
    if let Some(file) = FILE.lock().unwrap().as_mut() {
        let _ = writeln!(file, "{text}");
    }
}

#[macro_export]
macro_rules! slog {
    ($($arg:tt)*) => { $crate::log::line(&format!($($arg)*)) };
}

/// Play was pressed: remember where this launch's lines start.
pub fn mark() {
    let len = FILE.lock().unwrap().as_ref().and_then(|f| f.metadata().ok()).map(|m| m.len()).unwrap_or(0);
    MARK.store(len, std::sync::atomic::Ordering::Relaxed);
}

/// The shell log's path and the last `mark`, if the log is open.
pub fn marked() -> Option<(std::path::PathBuf, u64)> {
    PATH.lock().unwrap().clone().map(|p| (p, MARK.load(std::sync::atomic::Ordering::Relaxed)))
}
