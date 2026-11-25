//! Settings > Game > Show the game log (`showGameLogConsole`): a live log window beside each game.
//!
//! The game's stdout and stderr already go to `<instance>/logs/launcher-<stamp>.log` (run.rs `start`), so the
//! window follows that file: `v2/gamelog.html` asks `gamelog.read {pid, from}` a few times a second and gets the
//! bytes written since `from`. Nothing is piped, so a closed or crashed window can never stall the game.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// One read at most this much, so a log that grew by megabytes while the window was hidden comes in pieces.
const CHUNK: u64 = 256 * 1024;

struct Watched {
    log: PathBuf,
    profile: String,
}

static GAMES: Mutex<Option<HashMap<u32, Watched>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<u32, Watched>) -> R) -> R {
    let mut guard = GAMES.lock().unwrap_or_else(|p| p.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// A game just started: open its log window when the setting is on. Never takes focus from the game.
pub fn game_started(app: &AppHandle, pid: u32, log: &str, profile: &str) {
    let on = app.state::<crate::state::StateHub>().get(&["settings", "showGameLogConsole"]).and_then(|v| v.as_bool()).unwrap_or(false);
    if !on || log.trim().is_empty() {
        return;
    }
    with(|g| g.insert(pid, Watched { log: PathBuf::from(log), profile: profile.to_string() }));
    let app = app.clone();
    let title = format!("Game log \u{00b7} {profile}");
    // Windows are made on the main thread.
    let _ = app.clone().run_on_main_thread(move || {
        let label = format!("gamelog-{pid}");
        if app.get_webview_window(&label).is_some() {
            return;
        }
        let built = WebviewWindowBuilder::new(&app, label, WebviewUrl::App(format!("v2/gamelog.html?pid={pid}").into()))
            .title(title)
            .inner_size(820.0, 520.0)
            .min_inner_size(420.0, 240.0)
            .focused(false)
            .build();
        if let Err(e) = built {
            crate::slog!("[gamelog] could not open the log window for pid {pid}: {e}");
        }
    });
}

/// `gamelog.read {pid, from}`: `{ok, text, next, alive, profile}`. `from` past the end (a log that was replaced)
/// starts again at 0.
pub async fn handle(_app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if action != "gamelog.read" {
        return None;
    }
    let pid = request["pid"].as_u64().unwrap_or(0) as u32;
    let from = request["from"].as_u64().unwrap_or(0);
    let Some((log, profile)) = with(|g| g.get(&pid).map(|w| (w.log.clone(), w.profile.clone()))) else {
        return Some(Ok(json!({ "ok": false, "error": "This game's log is no longer open." }).to_string()));
    };
    let alive = crate::play::pid_alive(pid);
    let answer = tauri::async_runtime::spawn_blocking(move || read_from(&log, from)).await.unwrap_or_else(|e| Err(e.to_string()));
    Some(Ok(match answer {
        Ok((text, next)) => json!({ "ok": true, "text": text, "next": next, "alive": alive, "profile": profile }),
        Err(e) => json!({ "ok": false, "error": e, "alive": alive, "profile": profile }),
    }
    .to_string()))
}

/// The bytes from `from` (at most CHUNK) as text, and where the next read starts. A cut through a UTF-8 character
/// is held back for the next read rather than shown as a replacement character.
fn read_from(log: &PathBuf, from: u64) -> Result<(String, u64), String> {
    let mut file = std::fs::File::open(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let start = if from > len { 0 } else { from };
    let want = (len - start).min(CHUNK);
    if want == 0 {
        return Ok((String::new(), start));
    }
    file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut bytes = vec![0u8; want as usize];
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let keep = match std::str::from_utf8(&bytes) {
        Ok(_) => bytes.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => bytes.len(),
    };
    bytes.truncate(keep);
    Ok((String::from_utf8_lossy(&bytes).into_owned(), start + keep as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_in_order_and_holds_back_a_split_character() {
        let dir = std::env::temp_dir().join(format!("sc-gamelog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher.log");
        // "ab" then the first byte of "é" (0xC3 0xA9): the half character waits for the next read.
        std::fs::write(&log, [b'a', b'b', 0xC3]).unwrap();
        assert_eq!(read_from(&log, 0).unwrap(), ("ab".to_string(), 2));
        std::fs::write(&log, [b'a', b'b', 0xC3, 0xA9, b'\n']).unwrap();
        assert_eq!(read_from(&log, 2).unwrap(), ("\u{e9}\n".to_string(), 5));
        assert_eq!(read_from(&log, 5).unwrap(), (String::new(), 5));
        // A log shorter than where we were (replaced) starts over.
        assert_eq!(read_from(&log, 99).unwrap().1, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
