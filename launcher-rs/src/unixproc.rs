//! Watching and stopping the game off Windows, from /proc - what play.rs and watch.rs do with process
//! handles, ToolHelp snapshots and GetProcessTimes on Windows.
//!
//! One difference shapes this file: on Linux only the PARENT can read a child's exit code, and the parent
//! here is `run.rs`'s "sour-run-exit" thread, which owns the `Child` and reaps it. So that thread records
//! the code (`record_exit`) and everyone else reads it from there (`exit_code`), where Windows would just
//! ask the handle.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static EXITS: Mutex<Option<HashMap<u32, i32>>> = Mutex::new(None);

/// Called by the thread that reaped `pid`.
pub fn record_exit(pid: u32, code: i32) {
    EXITS.lock().unwrap().get_or_insert_with(HashMap::new).insert(pid, code);
}

/// The exit code of a game this launcher started, waiting up to `wait` for its reaper to file it.
pub fn exit_code(pid: u32, wait: Duration) -> Option<i32> {
    let deadline = Instant::now() + wait;
    loop {
        if let Some(code) = EXITS.lock().unwrap().as_ref().and_then(|m| m.get(&pid).copied()) {
            return Some(code);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

// ---- Linux: /proc ---------------------------------------------------------------------------------

/// `/proc/<pid>/stat` split after the command name (which may itself hold spaces and parentheses):
/// field 0 is the state, field 1 the parent pid, field 19 the start time in clock ticks since boot.
#[cfg(not(target_os = "macos"))]
fn stat_fields(pid: u32) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = &text[text.rfind(')')? + 1..];
    Some(after.split_whitespace().map(str::to_string).collect())
}

/// Running: present and neither a zombie (ended, not yet reaped) nor dead.
#[cfg(not(target_os = "macos"))]
pub fn alive(pid: u32) -> bool {
    stat_fields(pid).and_then(|f| f.first().cloned()).is_some_and(|state| state != "Z" && state != "X")
}

/// Polls until `pid` has ended or `ms` passed. True once it has ended.
pub fn wait(pid: u32, ms: u32) -> bool {
    let deadline = Instant::now() + Duration::from_millis(ms as u64);
    loop {
        if !alive(pid) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50.min(ms.max(1)) as u64));
    }
}

/// When `pid` started, in epoch ms (btime from /proc/stat + its start ticks). None when unreadable.
#[cfg(not(target_os = "macos"))]
pub fn started_ms(pid: u32) -> Option<i64> {
    let ticks: i64 = stat_fields(pid)?.get(19)?.parse().ok()?;
    let btime: i64 = std::fs::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()?;
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if hz <= 0 {
        return None;
    }
    Some(btime * 1000 + ticks * 1000 / hz as i64)
}

/// Every (pid, parent) pair on the system, for `play::tree_below`.
#[cfg(not(target_os = "macos"))]
pub fn pairs() -> Vec<(u32, u32)> {
    let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter_map(|pid| Some((pid, stat_fields(pid)?.get(1)?.parse().ok()?)))
        .collect()
}

// ---- macOS: libproc (no /proc there) ----------------------------------------------------------------

/// The kernel's BSD record for `pid`: state, parent and start time.
#[cfg(target_os = "macos")]
fn bsd_info(pid: u32) -> Option<libc::proc_bsdinfo> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe { libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) };
    (n == size).then_some(info)
}

/// Running: present and not a zombie (SZOMB = 5, ended and not yet reaped).
#[cfg(target_os = "macos")]
pub fn alive(pid: u32) -> bool {
    bsd_info(pid).is_some_and(|i| i.pbi_status != 5)
}

/// When `pid` started, in epoch ms.
#[cfg(target_os = "macos")]
pub fn started_ms(pid: u32) -> Option<i64> {
    let i = bsd_info(pid)?;
    Some(i.pbi_start_tvsec as i64 * 1000 + i.pbi_start_tvusec as i64 / 1000)
}

/// Every (pid, parent) pair on the system, for `play::tree_below`.
#[cfg(target_os = "macos")]
pub fn pairs() -> Vec<(u32, u32)> {
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Room for processes started between the two calls.
    let mut pids = vec![0 as libc::c_int; count as usize + 64];
    let bytes = (pids.len() * std::mem::size_of::<libc::c_int>()) as libc::c_int;
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut libc::c_void, bytes) };
    pids.truncate(n.max(0) as usize);
    pids.into_iter()
        .filter(|p| *p > 0)
        .filter_map(|p| Some((p as u32, bsd_info(p as u32)?.pbi_ppid)))
        .collect()
}

/// SIGKILL, the Linux `TerminateProcess`.
pub fn kill(pid: u32) {
    if pid > 0 {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_is_alive_then_gone_with_its_code_and_start_time() {
        let mut child = std::process::Command::new("sh").args(["-c", "sleep 0.3; exit 7"]).spawn().unwrap();
        let pid = child.id();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!(alive(pid));
        let started = started_ms(pid).unwrap();
        assert!((started - now).abs() < 5_000, "start time {started} vs now {now}");
        assert!(pairs().iter().any(|(p, parent)| *p == pid && *parent == std::process::id()));
        let reaper = std::thread::spawn(move || {
            let code = child.wait().unwrap().code().unwrap();
            record_exit(pid, code);
        });
        assert!(wait(pid, 5_000));
        reaper.join().unwrap();
        assert!(!alive(pid));
        assert_eq!(exit_code(pid, Duration::from_millis(500)), Some(7));
    }

    #[test]
    fn kill_stops_a_child() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        kill(pid);
        let status = child.wait().unwrap();
        assert!(!status.success());
        assert!(!alive(pid));
    }
}
