//! The Home page's data (`home.data` + `home.setProfile`); its account card is accounts.rs's.
//!
//! Built here: the profile picker and its version line, the promo slides, the hero background and the shared
//! branding (both read from the disk cache branding.rs keeps in `<data>/branding`), the playtime numbers
//! (`<data>/stats/playtime.tsv`, through playtime.rs's reader). The Gold flag (which remembers the last answer
//! while the backend is unsure) rides along with the account facts.

use crate::state::StateHub;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const SPARK_BARS: usize = 24;
const STORE_URL: &str = "https://sourclient.com/store";
/// Every profile's newest worlds: `{ worlds: { <profile id>: [{ f: folder, t: last played ms }] } }`, six at most each,
/// newest first. "Last played" is level.dat's mtime - the game rewrites it on every save.
pub fn worlds(state: &Value) -> Value {
    let data = PathBuf::from(state["settings"]["dataDirectory"].as_str().unwrap_or(""));
    let mut out = serde_json::Map::new();
    for p in state["profiles"].as_array().into_iter().flatten() {
        let id = p["id"].as_str().unwrap_or("");
        if id.is_empty() {
            continue;
        }
        let name = p["name"].as_str().unwrap_or("");
        let name = if name.trim().is_empty() { "New Profile" } else { name };
        let saves = data.join("instances").join(crate::launch::safe(name)).join("saves");
        let mut list: Vec<(String, i64)> = std::fs::read_dir(&saves)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let folder = e.file_name().to_string_lossy().to_string();
                let level = e.path().join("level.dat");
                let t = std::fs::metadata(&level).ok()?.modified().ok()?;
                let ms = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
                (crate::launch::is_world_folder(&folder) && !folder.starts_with("sour-harness")).then_some((folder, ms))
            })
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1));
        list.truncate(6);
        out.insert(id.to_string(), Value::from(list.into_iter().map(|(f, t)| json!({ "f": f, "t": t })).collect::<Vec<_>>()));
    }
    json!({ "worlds": out })
}

const CHANGELOG_URL: &str = "https://sourclient.com/changelog";
const DISCORD_INVITE_URL: &str = "https://discord.gg/HNhbhrHRtW";
const DEFAULT_HERO: &str = "backgrounds/sour-default-background.jpg";

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    Some(match action {
        "home.data" => Ok(data(app).await.to_string()),
        // Quick join's server pictures, read from every servers.dat (servericons.rs).
        "home.serverIcons" => {
            let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
            let dir = PathBuf::from(state["settings"]["dataDirectory"].as_str().unwrap_or(""));
            Ok(tauri::async_runtime::spawn_blocking(move || crate::servericons::icons(&dir))
                .await
                .unwrap_or_else(|_| json!({ "icons": {} }))
                .to_string())
        }
        // Quick join's singleplayer worlds: each profile's most recently played saves.
        "home.worlds" => {
            let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
            Ok(tauri::async_runtime::spawn_blocking(move || worlds(&state))
                .await
                .unwrap_or_else(|_| json!({ "worlds": {} }))
                .to_string())
        }
        "home.setProfile" => set_profile(app, request["id"].as_str().unwrap_or("")).await,
        "shell.boot" => Ok(boot(app).await.to_string()),
        // The rail's open/closed is kept within a session; boot always opens it collapsed.
        "shell.setNavOpen" => crate::actions::set_many(app, vec![(vec!["settings".into(), "sidebarCompact".into()], json!(request["open"] != true))])
            .await
            .map(|_| json!({ "ok": true }).to_string()),
        "shell.open" => {
            let url = request["url"].as_str().unwrap_or("").to_string();
            if web_link(&url) {
                std::thread::spawn(move || {
                    if let Err(e) = crate::shots::win::open(&url) {
                        slog!("[home] could not open {url}: {e}");
                    }
                });
            } else if !url.is_empty() {
                slog!("[home] refused to open a non-web link: {url}");
            }
            Ok(json!({ "ok": true }).to_string())
        }
        _ => return None,
    })
}

/// `HomeActions.browse`'s gate: http(s) only, case-insensitive - a page must not hand the shell a file path.
pub fn web_link(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// `shell.boot`. The version rides on the facts answer; the accent is the look the Gold Theme uses.
async fn boot(app: &AppHandle) -> Value {
    let facts = crate::meinfo::facts(app).await;
    let theme_gold = crate::appearance::gold(app).await;
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let look = crate::appearance::Look::read(&state, &crate::install::home().to_string_lossy());
    let account = crate::accounts::card(app).await;
    let marker = crate::install::home().join(".sourclient").join("play-after-update");
    boot_view(&state, &facts, lower_hex(crate::appearance::accent_tokens(&look, theme_gold)), account, consume_play_after_update(&marker, now_ms()))
}

/// Lowercase `%02x`; appearance.data's tokens are upper. Same colour.
fn lower_hex(mut accent: Value) -> Value {
    if let Some(map) = accent.as_object_mut() {
        for (_, v) in map.iter_mut() {
            if let Some(s) = v.as_str().filter(|s| s.starts_with('#')) {
                *v = json!(s.to_ascii_lowercase());
            }
        }
    }
    accent
}

pub fn boot_view(state: &Value, facts: &Value, accent: Value, account: Value, play_after_update: bool) -> Value {
    let scale = state["settings"]["uiScale"].as_i64().filter(|s| *s > 0).unwrap_or(100);
    json!({
        "ok": true,
        "version": facts["version"].as_str().unwrap_or(""),
        "navOpen": false,
        "accent": accent,
        "uiScale": format!("{scale}%"),
        "account": account,
        "gold": facts["gold"].as_bool().unwrap_or(false),
        "showGuide": state["settings"]["firstRunGuideSeen"] != true,
        "playAfterUpdate": play_after_update,
    })
}

/// `consumePlayAfterUpdate`: true once, on the first boot after an update started from Play - read and
/// deleted, and honoured for 20 minutes only (a failed update's marker must not launch the game days later).
pub fn consume_play_after_update(marker: &Path, now_ms: i64) -> bool {
    let Ok(text) = std::fs::read_to_string(marker) else { return false };
    let _ = std::fs::remove_file(marker);
    text.trim().parse::<i64>().is_ok_and(|at| now_ms - at < 20 * 60_000)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// `home.setProfile`: select it if it exists (silently not, if not), then Home again.
async fn set_profile(app: &AppHandle, id: &str) -> Result<String, String> {
    let exists = app.state::<StateHub>().get(&["profiles"]).and_then(|p| p.as_array().map(|l| l.iter().any(|p| p["id"].as_str() == Some(id))));
    if !id.is_empty() && exists == Some(true) {
        crate::actions::set_many(app, vec![(vec!["activeProfileId".into()], json!(id))]).await?;
    }
    Ok(data(app).await.to_string())
}

async fn data(app: &AppHandle) -> Value {
    let gold = crate::meinfo::facts(app).await["gold"].as_bool().unwrap_or(false);
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let dir = PathBuf::from(state["settings"]["dataDirectory"].as_str().unwrap_or(""));
    let bundled = |rel: &str| app.asset_resolver().get(rel.to_string()).is_some();
    let stats = {
        let dir = dir.clone();
        tauri::async_runtime::spawn_blocking(move || stats(&dir, chrono::Local::now().date_naive())).await.unwrap_or_else(|_| empty_stats())
    };
    let account = crate::accounts::card(app).await;
    view(&state, &dir, gold, stats, &bundled, account)
}

/// The answer (key order is fixed).
pub fn view(state: &Value, dir: &Path, gold: bool, stats: Value, bundled: &dyn Fn(&str) -> bool, account: Value) -> Value {
    let branding = branding(dir);
    json!({
        "ok": true,
        "gold": gold,
        "stats": stats,
        "profiles": profiles(state),
        "versions": versions(state),
        "promo": promo(dir, bundled),
        "hero": hero(state, dir, gold, &branding),
        "branding": branding_view(dir, &branding),
        "account": account,
    })
}

/// `AppState.getActiveProfile`: the active id, else the first.
fn active_profile(state: &Value) -> Option<&Value> {
    let list = state["profiles"].as_array()?;
    let id = state["activeProfileId"].as_str().unwrap_or("");
    list.iter().find(|p| p["id"].as_str() == Some(id)).or_else(|| list.first())
}

fn profiles(state: &Value) -> Value {
    let active = active_profile(state).and_then(|p| p["id"].as_str()).map(str::to_string);
    let rows: Vec<Value> = state["profiles"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|p| p.is_object())
                .map(|p| {
                    json!({
                        "id": p["id"],
                        "name": crate::profiles::profile_name(p),
                        "version": crate::profiles::profile_version(p),
                        "loader": crate::profiles::profile_loader(p),
                        "active": active.is_some() && p["id"].as_str() == active.as_deref(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Value::Array(rows)
}

fn versions(state: &Value) -> Value {
    let selected = active_profile(state).map(crate::profiles::profile_version).unwrap_or_else(|| crate::profiles::CLIENT_VERSION.to_string());
    json!({
        "items": [selected],
        "selected": selected,
        "note": format!(
            "This profile's version. Change it on the Profiles page \u{2014} Forge runs on {}, Fabric on {}, Vanilla runs on any release.",
            crate::profiles::FORGE_VERSIONS.join(", "),
            crate::profiles::FABRIC_VERSIONS.join(", ")
        ),
    })
}

fn promo(dir: &Path, bundled: &dyn Fn(&str) -> bool) -> Value {
    let slide = |tag: &str, title: &str, subtitle: &str, cta: &str, url: &str, key: &str| {
        json!({ "tag": tag, "title": title, "subtitle": subtitle, "cta": cta, "url": url, "art": promo_art(dir, key, bundled), "key": key })
    };
    json!([
        slide("COMMUNITY", "Join the Discord", "Squads, drops and live support.", "Open Discord", DISCORD_INVITE_URL, "discord"),
        slide("COSMETICS", "Cape drops", "Fresh cloaks land in the store.", "Browse the store", STORE_URL, "capes"),
        slide("RELEASE", "What's new", "See what changed in this build.", "Read notes", CHANGELOG_URL, "changelog"),
    ])
}

/// `promoArtUrl`: an override in `<data>/branding/promo/<key>.png|jpg|jpeg`, else the bundled art, else none.
fn promo_art(dir: &Path, key: &str, bundled: &dyn Fn(&str) -> bool) -> Value {
    for ext in [".png", ".jpg", ".jpeg"] {
        let file = dir.join("branding").join("promo").join(format!("{key}{ext}"));
        if file.is_file() {
            return json!(uri(&file));
        }
    }
    let rel = format!("brand/promo/{key}.png");
    if bundled(&rel) {
        json!(rel)
    } else {
        Value::Null
    }
}

/// `heroBackgroundUrl`: the player's own picture (Gold, background switched on, the file there), else the
/// shared branding background, else the default.
pub(crate) fn hero(state: &Value, dir: &Path, gold: bool, branding: &Value) -> Value {
    let enabled = state["settings"]["backgroundEnabled"].as_bool().unwrap_or(true);
    if enabled && gold {
        let custom = state["settings"]["backgroundImagePath"].as_str().unwrap_or("");
        if !custom.trim().is_empty() && Path::new(custom).is_file() {
            return json!(uri(Path::new(custom)));
        }
    }
    match shared_background(dir, branding) {
        Some(file) => json!(uri(&file)),
        None => json!(DEFAULT_HERO),
    }
}

/// `<data>/branding/shared.json`, or an empty `{set: false}`.
pub(crate) fn branding(dir: &Path) -> Value {
    std::fs::read_to_string(dir.join("branding").join("shared.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({ "set": false }))
}

/// Only when the branding names one (`background` not blank) AND it was downloaded.
fn shared_background(dir: &Path, branding: &Value) -> Option<PathBuf> {
    if branding["background"].as_str().unwrap_or("").trim().is_empty() {
        return None;
    }
    ["png", "jpg"].iter().map(|ext| dir.join("branding").join(format!("shared-background.{ext}"))).find(|f| f.is_file())
}

pub(crate) fn branding_view(dir: &Path, b: &Value) -> Value {
    let background = shared_background(dir, b).map(|f| format!("{}?v={}", uri(&f), java_concat(&b["updatedAt"])));
    let mut out = Map::new();
    out.insert("set".into(), json!(b["set"] == true));
    out.insert("stories".into(), b["stories"].clone());
    out.insert("ads".into(), b["ads"].clone());
    out.insert("background".into(), background.map(Value::from).unwrap_or(Value::Null));
    out.insert("updatedAt".into(), b["updatedAt"].clone());
    Value::Object(out)
}

/// `"" + object` for a JSON value: null reads "null", an integral number its digits.
fn java_concat(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_i64().map(|i| i.to_string()).unwrap_or_else(|| n.to_string()),
        other => other.to_string(),
    }
}

fn uri(path: &Path) -> String {
    crate::shots::file_uri(&path.to_string_lossy())
}

/// Stats: every session (all accounts), total hours, the top server (ties in a fixed hash order), and
/// the last 24 local days as a spark line scaled to the busiest day.
pub fn stats(dir: &Path, today: chrono::NaiveDate) -> Value {
    let all = crate::playtime::read_all(&dir.to_string_lossy());
    let mut total = 0i64;
    let mut servers = crate::playtime::JavaMap::default();
    let mut days = [0i64; SPARK_BARS];
    for s in &all {
        let ms = s.duration();
        total += ms;
        for server in &s.servers {
            servers.merge(server, ms);
        }
        let back = (today - crate::playtime::day_of(s.start)).num_days();
        if (0..SPARK_BARS as i64).contains(&back) {
            days[SPARK_BARS - 1 - back as usize] += ms;
        }
    }
    let peak = days.iter().copied().max().unwrap_or(0);
    let spark: Vec<f64> = days.iter().map(|&d| if peak > 0 { d as f64 / peak as f64 } else { 0.0 }).collect();
    json!({
        "total": format!("{}h {}m", total / 3_600_000, (total % 3_600_000) / 60_000),
        "sessions": all.len().to_string(),
        "topServer": servers.max_key().unwrap_or_else(|| "\u{2014}".into()),
        "spark": spark,
    })
}

fn empty_stats() -> Value {
    json!({ "total": "\u{2014}", "sessions": "\u{2014}", "topServer": "\u{2014}", "spark": vec![0.0; SPARK_BARS] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-home-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state(dir: &Path) -> Value {
        json!({
            "activeProfileId": "p2",
            "settings": { "dataDirectory": dir.to_string_lossy() },
            "profiles": [ { "id": "p1", "name": "", "gameVersion": "" }, { "id": "p2", "name": "Mods", "gameVersion": "1.20.1", "modLoader": "Forge" } ],
        })
    }

    #[test]
    fn profiles_versions_and_promo_read_like_java() {
        let dir = scratch("view");
        let v = view(&state(&dir), &dir, false, empty_stats(), &|rel| rel == "brand/promo/discord.png", json!({}));
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["ok", "gold", "stats", "profiles", "versions", "promo", "hero", "branding", "account"]);
        assert_eq!(v["profiles"][0], json!({ "id": "p1", "name": "New Profile", "version": "1.8.9", "loader": "Vanilla", "active": false }));
        assert_eq!(v["profiles"][1]["active"], true);
        assert_eq!(v["versions"]["selected"], "1.20.1");
        assert_eq!(v["versions"]["note"], "This profile's version. Change it on the Profiles page \u{2014} Forge runs on 1.20.1, 1.12.2, 1.8.9, Fabric on 1.21.11, Vanilla runs on any release.");
        assert_eq!(v["promo"][0]["art"], "brand/promo/discord.png");
        assert!(v["promo"][1]["art"].is_null());
        assert_eq!(v["hero"], DEFAULT_HERO);
        assert_eq!(v["branding"], json!({ "set": false, "stories": null, "ads": null, "background": null, "updatedAt": null }));
        // A promo override and a downloaded shared background win.
        std::fs::create_dir_all(dir.join("branding/promo")).unwrap();
        std::fs::write(dir.join("branding/promo/capes.jpg"), b"x").unwrap();
        std::fs::write(dir.join("branding/shared.json"), r#"{"set":true,"stories":[1],"ads":[],"background":"/b.png","updatedAt":1731000000000}"#).unwrap();
        std::fs::write(dir.join("branding/shared-background.png"), b"x").unwrap();
        let v = view(&state(&dir), &dir, false, empty_stats(), &|_| false, json!({}));
        assert!(v["promo"][1]["art"].as_str().unwrap().starts_with("file:///") && v["promo"][1]["art"].as_str().unwrap().ends_with("/branding/promo/capes.jpg"));
        assert!(v["hero"].as_str().unwrap().ends_with("/branding/shared-background.png"));
        assert!(v["branding"]["background"].as_str().unwrap().ends_with("shared-background.png?v=1731000000000"));
        assert_eq!((v["branding"]["set"].as_bool(), v["branding"]["stories"].clone()), (Some(true), json!([1])));
        // A Gold player's own picture beats it; without Gold it is ignored.
        let own = dir.join("own.png");
        std::fs::write(&own, b"x").unwrap();
        let mut s = state(&dir);
        s["settings"]["backgroundImagePath"] = json!(own.to_string_lossy());
        assert!(view(&s, &dir, true, empty_stats(), &|_| false, json!({}))["hero"].as_str().unwrap().ends_with("/own.png"));
        assert!(view(&s, &dir, false, empty_stats(), &|_| false, json!({}))["hero"].as_str().unwrap().ends_with("shared-background.png"));
        s["settings"]["backgroundEnabled"] = json!(false);
        assert!(view(&s, &dir, true, empty_stats(), &|_| false, json!({}))["hero"].as_str().unwrap().ends_with("shared-background.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn boot_reads_like_java() {
        let state = json!({ "settings": { "uiScale": 0, "firstRunGuideSeen": true } });
        let b = boot_view(&state, &json!({ "version": "1.1.13", "gold": true }), json!({ "fill": "#087815" }), json!({ "signedIn": false }), false);
        let keys: Vec<&String> = b.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["ok", "version", "navOpen", "accent", "uiScale", "account", "gold", "showGuide", "playAfterUpdate"]);
        assert_eq!((b["uiScale"].as_str(), b["showGuide"].as_bool(), b["navOpen"].as_bool(), b["gold"].as_bool()), (Some("100%"), Some(false), Some(false), Some(true)));
        assert_eq!(lower_hex(json!({ "hover": "#0AA01D", "fillRgb": "8, 120, 21" })), json!({ "hover": "#0aa01d", "fillRgb": "8, 120, 21" }));
        let fresh = boot_view(&json!({ "settings": { "uiScale": 125 } }), &Value::Null, json!({}), json!({}), true);
        assert_eq!((fresh["uiScale"].as_str(), fresh["showGuide"].as_bool(), fresh["version"].as_str(), fresh["gold"].as_bool()), (Some("125%"), Some(true), Some(""), Some(false)));
    }

    #[test]
    fn the_update_marker_is_read_once_and_only_for_twenty_minutes() {
        let dir = scratch("marker");
        let marker = dir.join("play-after-update");
        std::fs::write(&marker, "1000000").unwrap();
        assert!(consume_play_after_update(&marker, 1000000 + 19 * 60_000));
        assert!(!marker.exists(), "deleted on read");
        assert!(!consume_play_after_update(&marker, 0), "gone = no");
        std::fs::write(&marker, "1000000").unwrap();
        assert!(!consume_play_after_update(&marker, 1000000 + 20 * 60_000));
        assert!(!marker.exists());
        std::fs::write(&marker, "garbage").unwrap();
        assert!(!consume_play_after_update(&marker, 0));
        assert!(!marker.exists(), "an unreadable marker is deleted too");
    }

    #[test]
    fn only_web_links_open() {
        assert!(web_link("https://discord.gg/x") && web_link("HTTP://a") && web_link("http://x"));
        assert!(!web_link("file:///C:/Windows/system32/calc.exe") && !web_link("C:\\x.exe") && !web_link("") && !web_link("https:/x"));
    }

    #[test]
    fn the_stats_count_every_session_and_scale_the_spark_to_the_busiest_day() {
        let dir = scratch("stats");
        std::fs::create_dir_all(dir.join("stats")).unwrap();
        let today = chrono::Local::now().date_naive();
        let at = |days_back: i64, hour: u32| {
            let d = today - chrono::Duration::days(days_back);
            chrono::TimeZone::from_local_datetime(&chrono::Local, &d.and_hms_opt(hour, 0, 0).unwrap()).unwrap().timestamp_millis()
        };
        let rows = [
            format!("{}\t{}\tp\t1.8.9\thypixel.net\tu", at(0, 10), at(0, 10) + 2 * 3_600_000),
            format!("{}\t{}\tp\t1.8.9\tminemen.club\tu", at(1, 10), at(1, 10) + 3_600_000),
            format!("{}\t{}\tp\t1.8.9\t\tu", at(40, 10), at(40, 10) + 30 * 60_000),
        ];
        std::fs::write(dir.join("stats/playtime.tsv"), rows.join("\n")).unwrap();
        let s = stats(&dir, today);
        assert_eq!(s["total"], "3h 30m");
        assert_eq!(s["sessions"], "3");
        assert_eq!(s["topServer"], "hypixel.net");
        let spark = s["spark"].as_array().unwrap();
        assert_eq!(spark.len(), 24);
        assert_eq!((spark[23].as_f64(), spark[22].as_f64(), spark[0].as_f64()), (Some(1.0), Some(0.5), Some(0.0)));
        let none = stats(&scratch("none"), today);
        assert_eq!((none["total"].as_str(), none["topServer"].as_str()), (Some("0h 0m"), Some("\u{2014}")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
