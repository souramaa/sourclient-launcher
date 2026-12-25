//! Performance data the player chose to share: the popup's answer, the Privacy switch and the weekly send.
//!
//! Off until the player presses Share. While on, `launch.rs` hands the game a folder (`launch_flag`), the game saves
//! what it measured there (the mod's `SourPerfShare`), and once a week `build` turns those files into one report per
//! game version and POSTs it to `<backend>/client/perf`: no account, no token, no id. Sent files are deleted. Turning
//! it off deletes the folder, which is also what stops a game that is already running.
//!
//! `perf-last-report.json` keeps the bodies exactly as they were sent; the page's Last report is drawn from it.
//! The backend copies only the fields it knows - a new field goes in both, in the page's
//! `perfRows` and in PRIVACY_POLICY.md 1.1.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;
/// Files older than this were never enough for a report and say nothing about the current build.
const STALE_MS: i64 = 30 * 24 * 3600 * 1000;
/// Less play than this makes a poor average; it waits for the next week's play instead.
const MIN_SECONDS: i64 = 600;

/// Held while sending and while switching, so an answer of "off" cannot land in the middle of a send.
static BUSY: Mutex<()> = Mutex::new(());

fn root(home: &Path) -> PathBuf {
    home.join(".sourclient").join("perf-data")
}

fn last_file(home: &Path) -> PathBuf {
    home.join(".sourclient").join("perf-last-report.json")
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    let hub = app.state::<crate::state::StateHub>();
    let home = crate::install::home();
    Some(match action {
        "perf.get" => {
            let settings = hub.get(&["settings"]).unwrap_or(Value::Null);
            let last = std::fs::read_to_string(last_file(&home)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
            Ok(json!({
                "ok": true,
                "ask": settings["perfShare"].is_null() && !crate::exports::backend_base_url(&settings).is_empty(),
                "on": settings["perfShare"] == json!(true),
                "last": last,
            })
            .to_string())
        }
        // The popup saves "no" as it opens, so closing it any way but Share leaves this off and it is not asked again.
        "perf.set" => {
            let on = request["on"] == json!(true);
            let saved = tauri::async_runtime::spawn_blocking({
                let app = app.clone();
                move || {
                    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
                    let hub = app.state::<crate::state::StateHub>();
                    // Off is saved before the files go: a failure half way must leave it off.
                    hub.set(&["settings", "perfShare"], json!(on)).map_err(|e| format!("500: could not save: {e}"))?;
                    if on {
                        hub.set(&["settings", "perfShareSince"], json!(now_ms())).map_err(|e| format!("500: could not save: {e}"))?;
                    } else if let Err(e) = remove_data(&crate::install::home()) {
                        crate::slog!("[perf] could not delete the saved data: {e}");
                    }
                    Ok::<(), String>(())
                }
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            saved.map(|_| json!({ "ok": true }).to_string())
        }
        _ => return None,
    })
}

fn remove_data(home: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(root(home)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The game's `-Dsourclient.perfshare=<folder>`, only while sharing is on. A folder per launcher version, so a report
/// names the version its numbers came from even when an update lands mid-week.
pub fn launch_flag(settings: &Value, home: &Path) -> Option<String> {
    if settings["perfShare"] != json!(true) {
        return None;
    }
    let dir = root(home).join(crate::meinfo::VERSION);
    std::fs::create_dir_all(&dir).ok()?;
    Some(format!("-Dsourclient.perfshare={}", dir.to_string_lossy()))
}

/// main.rs setup: a minute after start, then hourly.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            send_due(&app);
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

fn send_due(app: &AppHandle) {
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let hub = app.state::<crate::state::StateHub>();
    let settings = hub.get(&["settings"]).unwrap_or(Value::Null);
    let base = crate::exports::backend_base_url(&settings);
    let now = now_ms();
    if settings["perfShare"] != json!(true) || base.is_empty() || now - settings["perfShareSince"].as_i64().unwrap_or(now) < WEEK_MS {
        return;
    }
    let home = crate::install::home();
    let reports = build(&read_files(&root(&home), now), crate::launch::total_ram_mb());
    let mut sent = vec![];
    for (body, files) in reports {
        let text = body.to_string();
        let answer = crate::http::Client::new().and_then(|c| c.exchange("POST", &format!("{base}/client/perf"), Some("Content-Type: application/json"), Some(text.as_bytes())));
        match answer {
            Ok((204, _)) => {
                for f in files {
                    let _ = std::fs::remove_file(f);
                }
                sent.push(body);
            }
            Ok((status, _)) => crate::slog!("[perf] not sent, the backend answered {status}"),
            Err(e) => crate::slog!("[perf] not sent: {e}"),
        }
    }
    if sent.is_empty() {
        return; // nothing to send, or no connection: the files stay and the next hour tries again
    }
    let _ = crate::state::write_atomic(&last_file(&home), &json!({ "at": now, "reports": sent }).to_string());
    if let Err(e) = hub.set(&["settings", "perfShareSince"], json!(now)) {
        crate::slog!("[perf] could not save when the report was sent: {e}");
    }
}

/// One saved file: the launcher version it was measured under, where it is, and what it holds.
struct Saved {
    client: String,
    path: PathBuf,
    data: Value,
}

fn read_files(root: &Path, now: i64) -> Vec<Saved> {
    let mut out = vec![];
    for folder in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let client = folder.file_name().to_string_lossy().into_owned();
        for f in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let path = f.path();
            let modified = f.metadata().and_then(|m| m.modified()).map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis()).unwrap_or(now);
            if now - modified > STALE_MS {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            if path.extension().is_some_and(|e| e == "json") {
                if let Some(data) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                    out.push(Saved { client: client.clone(), path, data });
                }
            }
        }
    }
    out
}

fn n(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or(0)
}

/// One report per game version, with every file of that version to delete once it is sent. Files are only added
/// together when the PC, the settings and the launcher version match; the setup played the longest is the one reported.
fn build(files: &[Saved], ram_mb: u64) -> Vec<(Value, Vec<PathBuf>)> {
    let mut games: BTreeMap<String, BTreeMap<String, Vec<&Saved>>> = BTreeMap::new();
    for f in files {
        let setup = json!([f.client, f.data["cpu"], f.data["gpu"], f.data["width"], f.data["height"], f.data["chunks"], f.data["shaders"], f.data["vulkan"]]).to_string();
        games.entry(f.data["game"].as_str().unwrap_or("").to_string()).or_default().entry(setup).or_default().push(f);
    }
    games
        .into_iter()
        .filter_map(|(game, setups)| {
            let paths = setups.values().flatten().map(|f| f.path.clone()).collect();
            let best = setups.into_values().max_by_key(|l| l.iter().map(|f| n(&f.data, "seconds")).sum::<i64>())?;
            Some((report(&game, &best, ram_mb)?, paths))
        })
        .collect()
}

fn report(game: &str, files: &[&Saved], ram_mb: u64) -> Option<Value> {
    let sum = |key: &str| files.iter().map(|f| n(&f.data, key)).sum::<i64>();
    let seconds = sum("seconds");
    if seconds < MIN_SECONDS {
        return None;
    }
    let longest = files.iter().max_by_key(|f| n(&f.data, "seconds"))?;
    let d = &longest.data;
    let avg = sum("frames") as f64 / seconds as f64;
    let mut out = json!({
        "v": 1,
        "game": game,
        "client": longest.client,
        "fps": { "avg": avg.round(), "low1": low1(files)?.min(avg).round(), "stutters": sum("stutters"), "minutes": seconds / 60 },
        "play": { "lobbyMin": sum("lobbySeconds") / 60, "gameMin": sum("gameSeconds") / 60 },
        "pc": {
            "cpu": tidy(d["cpu"].as_str().unwrap_or(""), 80),
            "threads": d["threads"],
            "gpu": tidy(d["gpu"].as_str().unwrap_or(""), 80),
            "driver": tidy(d["driver"].as_str().unwrap_or(""), 60),
            "ramGb": (ram_mb as f64 / 1024.0).round(),
            "os": std::env::consts::OS,
        },
        "settings": { "width": d["width"], "height": d["height"], "chunks": d["chunks"], "shaders": d["shaders"], "vulkan": d["vulkan"] },
        "memory": {
            "usedMb": d["usedMb"], "maxMb": d["maxMb"], "pauses": sum("pauses"), "pauseMs": sum("pauseMs"),
            "longestMs": files.iter().map(|f| n(&f.data, "longestMs")).max().unwrap_or(0),
        },
    });
    if let Some(threads) = files.iter().filter(|f| f.data["threadPct"].is_object()).max_by_key(|f| n(&f.data, "seconds")) {
        out["threadPct"] = threads.data["threadPct"].clone();
    }
    Some(out)
}

/// FPS over the slowest 1% of frames, from the quarter-millisecond buckets (the same meaning as the in-game 1% low).
fn low1(files: &[&Saved]) -> Option<f64> {
    let mut hist: BTreeMap<u32, i64> = BTreeMap::new();
    for f in files {
        for (bucket, count) in f.data["hist"].as_object().unwrap_or(&Map::new()) {
            *hist.entry(bucket.parse().ok()?).or_default() += count.as_i64()?;
        }
    }
    let total: i64 = hist.values().sum();
    let worst = (total / 100).max(1);
    let (mut left, mut ms) = (worst, 0.0);
    for (bucket, count) in hist.iter().rev() {
        let take = left.min(*count);
        ms += take as f64 * (f64::from(*bucket) + 0.5) / 4.0;
        left -= take;
        if left == 0 {
            break;
        }
    }
    (total > 0 && ms > 0.0).then(|| 1000.0 * worst as f64 / ms)
}

/// "12x Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz" -> "Intel Core i5-10400F", and only characters the backend takes.
fn tidy(raw: &str, max: usize) -> String {
    let mut s = raw.split('@').next().unwrap_or("").to_string();
    if let Some((count, rest)) = s.split_once("x ") {
        if !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit()) {
            s = rest.to_string();
        }
    }
    for junk in ["(R)", "(TM)", "(tm)", "/PCIe", "/SSE2"] {
        s = s.replace(junk, "");
    }
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || " .,()+/_-".contains(c) { c } else { ' ' }).collect();
    let s = s.split_whitespace().filter(|w| *w != "CPU").collect::<Vec<_>>().join(" ");
    let s = s.chars().take(max).collect::<String>().trim().to_string();
    if s.is_empty() { "Unknown".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(client: &str, name: &str, over: Value) -> Saved {
        let mut data = json!({ "v": 1, "game": "1.8.9", "cpu": "12x Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz", "gpu": "NVIDIA GeForce GTX 1650/PCIe/SSE2",
            "driver": "4.6.0 NVIDIA 581.42", "threads": 12, "width": 1920, "height": 1080, "chunks": 8, "shaders": false, "vulkan": true,
            "frames": 120000, "seconds": 600, "stutters": 3, "lobbySeconds": 120, "gameSeconds": 600, "usedMb": 2100, "maxMb": 4096,
            "pauses": 4, "pauseMs": 60, "longestMs": 30, "hist": { "20": 118800, "80": 1200 } });
        data.as_object_mut().unwrap().extend(over.as_object().unwrap().clone());
        Saved { client: client.into(), path: PathBuf::from(name), data }
    }

    #[test]
    fn sessions_of_one_setup_add_up() {
        let r = build(&[saved("1.1.13", "a", json!({})), saved("1.1.13", "b", json!({ "longestMs": 38, "threadPct": { "main": 90.5 } }))], 16_300);
        assert_eq!(r.len(), 1);
        let (body, files) = &r[0];
        assert_eq!(files.len(), 2);
        assert_eq!(body["fps"], json!({ "avg": 200.0, "low1": 50.0, "stutters": 6, "minutes": 20 }));
        assert_eq!(body["play"], json!({ "lobbyMin": 4, "gameMin": 20 }));
        assert_eq!(body["memory"]["longestMs"], 38);
        assert_eq!(body["threadPct"]["main"], 90.5);
        assert_eq!(body["pc"]["ramGb"], 16.0);
        assert_eq!(body["settings"]["vulkan"], true);
    }

    #[test]
    fn the_longest_setup_is_reported_and_every_file_goes() {
        let r = build(&[saved("1.1.13", "a", json!({})), saved("1.1.13", "b", json!({ "shaders": true, "seconds": 900 })), saved("1.1.14", "c", json!({ "game": "1.21.11" }))], 8192);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].0["game"], "1.21.11");
        assert_eq!(r[1].0["settings"]["shaders"], true);
        assert_eq!(r[1].1.len(), 2);
    }

    #[test]
    fn too_little_play_waits() {
        assert!(build(&[saved("1.1.13", "a", json!({ "seconds": 599 }))], 8192).is_empty());
    }

    #[test]
    fn hardware_names_are_tidied() {
        assert_eq!(tidy("12x Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz", 80), "Intel Core i5-10400F");
        assert_eq!(tidy("NVIDIA GeForce GTX 1650/PCIe/SSE2", 80), "NVIDIA GeForce GTX 1650");
        assert_eq!(tidy("AMD Radeon RX 6800 XT", 80), "AMD Radeon RX 6800 XT");
        assert_eq!(tidy("<>", 80), "Unknown");
    }

    #[test]
    fn the_game_is_told_only_while_sharing_is_on() {
        let home = std::env::temp_dir().join(format!("sour-perf-{}", std::process::id()));
        assert_eq!(launch_flag(&json!({}), &home), None);
        assert_eq!(launch_flag(&json!({ "perfShare": false }), &home), None);
        assert!(!root(&home).exists(), "off makes no folder");
        assert!(launch_flag(&json!({ "perfShare": true }), &home).unwrap().starts_with("-Dsourclient.perfshare="));
        remove_data(&home).unwrap();
        assert!(!root(&home).exists());
        remove_data(&home).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_report_has_only_the_agreed_fields() {
        let (body, _) = build(&[saved("1.1.13", "a", json!({ "threadPct": { "main": 90.5 } }))], 16_300).remove(0);
        let keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
        for k in &keys {
            assert!(["v", "game", "client", "fps", "play", "pc", "settings", "memory", "threadPct"].contains(k), "{k}");
        }
        assert_eq!(keys.len(), 9);
    }
}
