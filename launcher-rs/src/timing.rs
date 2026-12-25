//! Start-up timings in the shell log. For the first minute after the process starts, every bridge call and each step of the
//! account check writes one `[startup] +<ms since start> ...` line, so a slow start can be read straight off a
//! player's launcher-shell.log. Nothing is written after that minute.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

static START: OnceLock<Instant> = OnceLock::new();
const WINDOW: Duration = Duration::from_secs(60);

/// The process start, as near as the shell can tell: first thing in `main`.
pub fn start() {
    START.get_or_init(Instant::now);
}

/// Milliseconds since `start`.
pub fn since_ms() -> u128 {
    START.get_or_init(Instant::now).elapsed().as_millis()
}

/// Still inside the start-up minute.
pub fn on() -> bool {
    START.get_or_init(Instant::now).elapsed() < WINDOW
}

/// One `[startup]` line, inside the start-up minute only.
pub fn line(what: &str) {
    if on() {
        crate::log::line(&format!("[startup] +{}ms {what}", since_ms()));
    }
}

/// `what` and how long it took since `t0`, inside the start-up minute only.
pub fn took(what: &str, t0: Instant) {
    if on() {
        line(&format!("{what} ({} ms)", t0.elapsed().as_millis()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_runs_from_the_first_call() {
        start();
        let a = since_ms();
        std::thread::sleep(Duration::from_millis(5));
        assert!(since_ms() >= a + 5);
        assert!(on());
    }
}
