//! A profile's resource packs (the Resource packs tab).
//!
//! The packs are `<instance>/resourcepacks/*` (a `.zip`, or a folder with a `pack.mcmeta`), plus one level
//! into a plain folder (a player's own grouping, `1.8 Packs/x.zip`). Which are on, and in what order, is the
//! `resourcePacks:[...]` line of the instance's `options.txt` - the game's own record, so the game and this
//! tab always agree. That list runs from the LOWEST priority to the highest (the game reverses its on-screen
//! list when it saves), and the page lists top priority first, so it is turned round here both ways. On
//! 1.13+ a pack in the folder is spelled `file/<name>` and the game's built-in packs (`vanilla`, `fabric`,
//! ...) sit in the same list: those keep their place and are never shown.
//!
//! ⚠ 1.8.9 writes options.txt in the PC's code page with Windows line ends, so a pack named with a colour
//! code is a single 0xA7 byte, not UTF-8. `decode`/`encode` keep the file's own form; a reader that gave up
//! on it would hand back an empty file to save.
//!
//! The folder is often a junction into `.minecraft\resourcepacks` (shared with every profile), so adding a
//! pack adds it everywhere; the on/off list stays per profile. The game rewrites `options.txt` when it
//! closes, so a change made while it runs is lost - the reply says so (`running`).
//!
//! Actions: `packs.list`, `packs.set` (`on`: names, top first), `packs.openFolder`, `packs.add` (the picker).

use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const KEY: &str = "resourcePacks:";
/// pack.png past this is not read at all (a broken or joke pack can hold a huge one).
const ICON_MAX: u64 = 4 * 1024 * 1024;
/// The icon goes to the page at most this big: the tile is 40 px. Sent full size, 323 packs were 15 MB.
const ICON_SIDE: i32 = 64;

pub async fn handle(app: &AppHandle, action: &str, r: &Value) -> Option<Result<String, String>> {
    let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let Some(profile) = profile_of(&state, r) else { return Some(Ok(json!({ "error": "That profile no longer exists." }).to_string())) };
    let instance = crate::profmods::instance_of(&state, &profile);
    let modern = modern(&profile);
    let profile_id = text(&profile["id"]);
    Some(Ok(match action {
        "packs.list" => {
            // A first read of a big shared folder opens hundreds of zips (with no sign of progress people get
            // impatient), so the page gets `packs.progress {profileId, done, total}` as it goes - at most
            // ten a second, plus the last one.
            let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
            let mut tell = |done: usize, total: usize| {
                if done == total || last.elapsed() >= std::time::Duration::from_millis(100) {
                    last = std::time::Instant::now();
                    app.state::<crate::PushQueue>().push(app, json!({ "type": "packs.progress", "profileId": profile_id, "done": done, "total": total }));
                }
            };
            listing_with(&instance, modern, &profile_id, &mut tell).to_string()
        }
        "packs.set" => {
            let on: Vec<String> = r["on"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            if let Err(e) = set(&instance, modern, &on) {
                return Some(Ok(json!({ "error": format!("Could not save the pack order: {e}") }).to_string()));
            }
            let mut reply = listing(&instance, modern, &profile_id);
            reply["running"] = json!(crate::play::game_alive());
            reply.to_string()
        }
        "packs.openFolder" => {
            let dir = instance.join("resourcepacks");
            if let Err(e) = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| crate::profiles::open_folder(&dir)) {
                return Some(Ok(json!({ "error": format!("Could not open the folder: {e}") }).to_string()));
            }
            json!({ "ok": true }).to_string()
        }
        "packs.add" => {
            let (a, name) = (app.clone(), crate::profiles::profile_name(&profile));
            std::thread::spawn(move || {
                let owner = crate::shots::owner(&a);
                let picked = crate::appearance::pick_files(owner, &format!("Add resource packs to {name}"), "Resource packs (zip)", "*.zip");
                let message = match picked {
                    Ok(files) => add(&instance.join("resourcepacks"), &files),
                    Err(e) => Some(format!("Could not add that pack: {e}")),
                };
                let queue = a.state::<crate::PushQueue>();
                if let Some(message) = message {
                    queue.push(&a, json!({ "type": "toast", "message": message }));
                }
                queue.push(&a, json!({ "type": "packs.changed", "profileId": profile_id }));
            });
            json!({ "ok": true }).to_string()
        }
        _ => return None,
    }))
}

fn profile_of(state: &Value, r: &Value) -> Option<Value> {
    let list = state["profiles"].as_array()?;
    let id = r["profileId"].as_str().filter(|s| !s.is_empty()).or(state["activeProfileId"].as_str()).unwrap_or("");
    list.iter().find(|p| p["id"].as_str() == Some(id)).or_else(|| list.first()).cloned()
}

/// 1.13 and later spell a folder pack `file/<name>` in options.txt.
fn modern(profile: &Value) -> bool {
    let v = text(&profile["gameVersion"]);
    let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (major, minor) = (parts.next().unwrap_or(1), parts.next().unwrap_or(8));
    major > 1 || minor >= 13
}

// ---- options.txt ----------------------------------------------------------------------------------

/// How the file was written, so it goes back the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    utf8: bool,
    crlf: bool,
}

/// UTF-8 when it is, else byte-for-char (Latin-1: 0xA7 is `§` there, as in cp1252).
pub fn decode(bytes: &[u8]) -> (String, Form) {
    let crlf = bytes.windows(2).any(|w| w == b"\r\n");
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_string(), Form { utf8: true, crlf }),
        Err(_) => (bytes.iter().map(|&b| b as char).collect(), Form { utf8: false, crlf }),
    }
}

/// LF-joined text back to the file's own bytes and line ends.
pub fn encode(text: &str, form: Form) -> Vec<u8> {
    let text = if form.crlf { text.replace('\n', "\r\n") } else { text.to_string() };
    if form.utf8 {
        text.into_bytes()
    } else {
        text.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
    }
}

/// The `resourcePacks` list as written, lowest priority first.
pub fn read_order(options: &str) -> Vec<String> {
    options
        .lines()
        .find_map(|l| l.strip_prefix(KEY))
        .and_then(|v| serde_json::from_str::<Vec<String>>(v.trim()).ok())
        .unwrap_or_default()
}

/// options.txt (LF-joined) with its `resourcePacks` line replaced, or added at the end; every other line
/// untouched.
pub fn write_order(options: &str, order: &[String]) -> String {
    let line = format!("{KEY}{}", serde_json::to_string(order).unwrap_or_else(|_| "[]".into()));
    let mut found = false;
    let mut out: Vec<String> = options
        .lines()
        .map(|l| {
            if l.starts_with(KEY) {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        out.push(line);
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The on list (top first, as the page has it) turned into the game's list. Built-ins (1.13+) and entries
/// for packs this tab does not list (one it could not read, one deeper in a folder) keep their place at the
/// bottom, so a change here never drops something the player could not see.
pub fn merge_order(current: &[String], on_top_first: &[String], known: &[String], modern: bool) -> Vec<String> {
    let spell = |n: &str| if modern { format!("file/{n}") } else { n.to_string() };
    let shown = |e: &str| {
        let bare = if modern { e.strip_prefix("file/") } else { Some(e) };
        bare.map(|b| known.iter().any(|k| k == b)).unwrap_or(false)
    };
    let mut out: Vec<String> = current.iter().filter(|e| !shown(e)).cloned().collect();
    for n in on_top_first.iter().rev() {
        let s = spell(n);
        if known.iter().any(|k| k == n) && !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

fn set(instance: &Path, modern: bool, on_top_first: &[String]) -> std::io::Result<()> {
    let file = instance.join("options.txt");
    let (options, form) = match std::fs::read(&file) {
        Ok(bytes) => decode(&bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), Form { utf8: true, crlf: cfg!(windows) }),
        Err(e) => return Err(e),
    };
    let known: Vec<String> = scan(&instance.join("resourcepacks")).into_iter().map(|(n, _, _)| n).collect();
    let order = merge_order(&read_order(&options), on_top_first, &known, modern);
    std::fs::create_dir_all(instance)?;
    std::fs::write(&file, encode(&write_order(&options, &order), form))
}

// ---- the folder -----------------------------------------------------------------------------------

/// Every pack under the folder as (the name the game uses, path, meta).
fn scan(dir: &Path) -> Vec<(String, PathBuf, Meta)> {
    scan_with(dir, &mut |_, _| {})
}

/// `scan`, telling `progress(done, total)` after each entry it reads. The whole list - the top level plus one level
/// into each plain folder - is walked BEFORE any pack is opened, so `total` is final from the first push and the bar
/// only ever moves forward (a growing total made the bar jump back).
fn scan_with(dir: &Path, progress: &mut dyn FnMut(usize, usize)) -> Vec<(String, PathBuf, Meta)> {
    let todo = walk(dir);
    let total = todo.len();
    let mut out = Vec::new();
    for (done, (name, path)) in todo.into_iter().enumerate() {
        if let Some(meta) = read_pack_cached(&path) {
            out.push((name, path, meta));
        }
        progress(done + 1, total);
    }
    out
}

/// Every candidate under the folder, in read order: the top level first, then the entries of each plain folder (a
/// player's own grouping - a folder with no `pack.mcmeta`), one level deep only. Only directory listings and one
/// stat per folder; no pack is opened here.
fn walk(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut todo: Vec<(String, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        todo.push((e.file_name().to_string_lossy().into_owned(), e.path()));
    }
    let mut more = Vec::new();
    for (name, path) in &todo {
        if path.is_dir() && !path.join("pack.mcmeta").is_file() {
            for f in std::fs::read_dir(path).into_iter().flatten().flatten() {
                more.push((format!("{name}/{}", f.file_name().to_string_lossy()), f.path()));
            }
        }
    }
    todo.extend(more);
    todo
}

/// The Minecraft versions a resource pack's `pack_format` was made for. Past the newest
/// format this table knows, the pack is simply newer.
pub fn mc_for_format(format: i64) -> Option<&'static str> {
    Some(match format {
        1 => "1.6 - 1.8.9",
        2 => "1.9 - 1.10",
        3 => "1.11 - 1.12",
        4 => "1.13 - 1.14",
        5 => "1.15 - 1.16.1",
        6 => "1.16.2 - 1.16.5",
        7 => "1.17",
        8 => "1.18",
        9 => "1.19 - 1.19.2",
        10..=12 => "1.19.3",
        13 => "1.19.4",
        14..=15 => "1.20 - 1.20.1",
        16..=18 => "1.20.2",
        19..=22 => "1.20.3 - 1.20.4",
        23..=32 => "1.20.5 - 1.20.6",
        33..=34 => "1.21 - 1.21.1",
        35..=42 => "1.21.2 - 1.21.3",
        43..=46 => "1.21.4",
        47..=55 => "1.21.5",
        56..=63 => "1.21.6",
        64 => "1.21.7 - 1.21.8",
        f if f > 64 => "1.21.9 or newer",
        _ => return None,
    })
}

/// Every pack in the folder: on ones first (top priority first, numbered from 1), then the rest by name.
fn listing(instance: &Path, modern: bool, profile_id: &str) -> Value {
    listing_with(instance, modern, profile_id, &mut |_, _| {})
}

fn listing_with(instance: &Path, modern: bool, profile_id: &str, progress: &mut dyn FnMut(usize, usize)) -> Value {
    let dir = instance.join("resourcepacks");
    let options = std::fs::read(instance.join("options.txt")).map(|b| decode(&b).0).unwrap_or_default();
    let order: Vec<String> = read_order(&options)
        .into_iter()
        .filter_map(|e| if modern { e.strip_prefix("file/").map(str::to_string) } else { Some(e) })
        .rev()
        .collect();
    let mut packs: Vec<(Option<usize>, String, Value)> = Vec::new();
    for (name, path, meta) in scan_with(&dir, progress) {
        let at = order.iter().position(|o| o == &name);
        let (group, file) = name.rsplit_once('/').map(|(g, f)| (g.to_string(), f.to_string())).unwrap_or((String::new(), name.clone()));
        // 1.8.9 reads pack_format 1; its own menu marks anything else as made for another version
        let other = !modern && meta.format.map(|f| f != 1).unwrap_or(false);
        let row = json!({
            "name": name, "title": title_of(&file), "group": title_of(&group), "desc": meta.desc, "icon": meta.icon,
            "on": at.is_some(), "folder": path.is_dir(), "otherVersion": other,
            "format": meta.format, "mc": meta.format.and_then(mc_for_format),
        });
        packs.push((at, title_of(&file).to_lowercase(), row));
    }
    packs.sort_by(|a, b| match (a.0, b.0) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => a.1.cmp(&b.1),
    });
    let mut n = 0;
    let rows: Vec<Value> = packs
        .into_iter()
        .map(|(at, _, mut row)| {
            if at.is_some() {
                n += 1;
                row["order"] = json!(n);
            }
            row
        })
        .collect();
    json!({ "ok": true, "profileId": profile_id, "folder": dir.to_string_lossy(), "count": rows.len(), "packs": rows })
}

#[derive(Clone)]
struct Meta {
    desc: String,
    icon: Option<String>,
    format: Option<i64>,
}

/// `read_pack`, remembered per file by size and modified time: opening 300 zips each time the tab shows
/// took seconds.
fn read_pack_cached(path: &Path) -> Option<Meta> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Key = (u64, Option<std::time::SystemTime>);
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (Key, Option<Meta>)>>> = OnceLock::new();
    let meta = std::fs::metadata(path).ok()?;
    let key: Key = (meta.len(), meta.modified().ok());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((k, m)) = cache.lock().ok()?.get(path) {
        if *k == key {
            return m.clone();
        }
    }
    let found = read_pack(path);
    if let Ok(mut c) = cache.lock() {
        c.insert(path.to_path_buf(), (key, found.clone()));
    }
    found
}

/// A zip or folder with a `pack.mcmeta`; anything else is not a pack.
fn read_pack(path: &Path) -> Option<Meta> {
    let (mcmeta, png) = if path.is_dir() {
        let mcmeta = decode(&std::fs::read(path.join("pack.mcmeta")).ok()?).0;
        let png = path.join("pack.png");
        let png = std::fs::metadata(&png).ok().filter(|m| m.len() <= ICON_MAX).and_then(|_| std::fs::read(&png).ok());
        (mcmeta, png)
    } else if path.extension().map(|x| x.eq_ignore_ascii_case("zip")).unwrap_or(false) {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
        let mut raw = Vec::new();
        zip.by_name("pack.mcmeta").ok()?.read_to_end(&mut raw).ok()?;
        let png = zip.by_name("pack.png").ok().filter(|f| f.size() <= ICON_MAX).and_then(|mut f| {
            let mut b = Vec::new();
            f.read_to_end(&mut b).ok().map(|_| b)
        });
        (decode(&raw).0, png)
    } else {
        return None;
    };
    use base64::Engine;
    let icon = png
        .and_then(|b| crate::cloakimg::read_bounded(&b, ICON_SIDE))
        .map(|pic| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(pic.png())));
    let v = parse(&mcmeta);
    Some(Meta { desc: description(&v), icon, format: v["pack"]["pack_format"].as_i64() })
}

/// Some packs carry a BOM; one whose meta does not parse still lists, with no line.
fn parse(mcmeta: &str) -> Value {
    serde_json::from_str(mcmeta.trim_start_matches('\u{feff}')).unwrap_or(Value::Null)
}

/// `pack.description`: a string, or a text component (object or array); colour codes removed.
pub fn description(v: &Value) -> String {
    fn flat(v: &Value, out: &mut String) {
        match v {
            Value::String(s) => out.push_str(s),
            Value::Array(a) => a.iter().for_each(|x| flat(x, out)),
            Value::Object(o) => {
                if let Some(t) = o.get("text") {
                    flat(t, out);
                }
                if let Some(e) = o.get("extra") {
                    flat(e, out);
                }
            }
            _ => {}
        }
    }
    let mut out = String::new();
    flat(&v["pack"]["description"], &mut out);
    strip_codes(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_codes(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\u{a7}' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// The name a player reads: no `.zip`, no colour codes, `_` as spaces, runs of spaces as one.
pub fn title_of(name: &str) -> String {
    let base = if name.to_lowercase().ends_with(".zip") { &name[..name.len() - 4] } else { name };
    strip_codes(base).replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Copy the picked zips in. The toast, if any.
fn add(dir: &Path, picked: &[String]) -> Option<String> {
    if picked.is_empty() {
        return None;
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        return Some(format!("Could not add that pack: {e}"));
    }
    let mut added = Vec::new();
    for file in picked {
        let from = Path::new(file);
        let Some(name) = from.file_name() else { continue };
        if !from.is_file() || read_pack(from).is_none() {
            return Some(format!("{} is not a resource pack (it has no pack.mcmeta)", title_of(&name.to_string_lossy())));
        }
        if let Err(e) = std::fs::copy(from, dir.join(name)) {
            return Some(format!("Could not add that pack: {e}"));
        }
        added.push(title_of(&name.to_string_lossy()));
    }
    Some(match added.len() {
        1 => format!("Added {}", added[0]),
        n => format!("Added {n} packs"),
    })
}

fn text(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_line_round_trips_and_leaves_other_lines_alone() {
        let o = "version:1343\nresourcePacks:[\"Low.zip\",\"High.zip\"]\nlang:en_US\n";
        assert_eq!(read_order(o), vec!["Low.zip", "High.zip"]);
        let w = write_order(o, &["A.zip".into()]);
        assert_eq!(w, "version:1343\nresourcePacks:[\"A.zip\"]\nlang:en_US\n");
        assert_eq!(write_order("lang:en_US", &[]), "lang:en_US\nresourcePacks:[]\n");
        assert!(read_order("lang:en_US").is_empty());
    }

    #[test]
    fn a_code_page_file_with_windows_line_ends_comes_back_byte_for_byte() {
        // 1.8.9's own options.txt: a colour code is one 0xA7 byte, lines end \r\n
        let bytes = b"version:47\r\nresourcePacks:[\"1.8 Packs/\xa7alreyan.zip\"]\r\nlang:en_US\r\n".to_vec();
        let (text, form) = decode(&bytes);
        assert_eq!(read_order(&text), vec!["1.8 Packs/\u{a7}alreyan.zip"]);
        assert_eq!(encode(&write_order(&text, &read_order(&text)), form), bytes);
        let utf = "a:1\nb:\u{a7}x\n".as_bytes();
        let (t, f) = decode(utf);
        assert_eq!(encode(&t, f), utf);
    }

    #[test]
    fn the_page_order_is_turned_round_and_unlisted_entries_stay() {
        let known: Vec<String> = ["Top.zip", "Low.zip", "New.zip", "Old.zip"].iter().map(|s| s.to_string()).collect();
        // page: top priority first; game: lowest first
        assert_eq!(merge_order(&[], &["Top.zip".into(), "Low.zip".into()], &known, false), vec!["Low.zip", "Top.zip"]);
        let cur = vec!["vanilla".to_string(), "fabric".into(), "file/Old.zip".into()];
        assert_eq!(merge_order(&cur, &["New.zip".into()], &known, true), vec!["vanilla", "fabric", "file/New.zip"]);
        assert_eq!(merge_order(&cur, &[], &known, true), vec!["vanilla", "fabric"]);
        // a pack the tab could not read keeps its place; a name the folder does not have is not added
        assert_eq!(merge_order(&["Broken.zip".into()], &["Top.zip".into(), "Gone.zip".into()], &known, false), vec!["Broken.zip", "Top.zip"]);
    }

    #[test]
    fn descriptions_and_titles_read_cleanly() {
        assert_eq!(description(&parse(r#"{"pack":{"pack_format":1,"description":"§bSour §fPvP"}}"#)), "Sour PvP");
        assert_eq!(description(&parse(r#"{"pack":{"description":{"text":"A","extra":[{"text":" B"}]}}}"#)), "A B");
        assert_eq!(description(&parse("not json")), "");
        assert_eq!(title_of("\u{a7}6Faithful_32x.zip"), "Faithful 32x");
        assert_eq!(title_of("!     Dewier 140k.zip"), "! Dewier 140k");
    }

    #[test]
    fn a_folder_lists_on_packs_first_in_priority_order() {
        let dir = std::env::temp_dir().join(format!("sc-packs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rp = dir.join("resourcepacks");
        for n in ["Alpha", "Beta", "Gamma", "Group/Delta"] {
            std::fs::create_dir_all(rp.join(n)).unwrap();
            std::fs::write(rp.join(n).join("pack.mcmeta"), format!(r#"{{"pack":{{"pack_format":1,"description":"{n} pack"}}}}"#)).unwrap();
        }
        std::fs::create_dir_all(rp.join("not-a-pack")).unwrap();
        set(&dir, false, &["Group/Delta".into(), "Gamma".into(), "Alpha".into()]).unwrap();
        let l = listing(&dir, false, "p");
        let names: Vec<&str> = l["packs"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["Group/Delta", "Gamma", "Alpha", "Beta"]);
        assert_eq!(l["packs"][0]["order"], 1);
        assert_eq!(l["packs"][0]["group"], "Group");
        assert_eq!(l["packs"][2]["order"], 3);
        assert_eq!(l["packs"][3]["on"], false);
        assert_eq!(l["packs"][2]["desc"], "Alpha pack");
        assert_eq!(l["packs"][0]["mc"], "1.6 - 1.8.9");
        let mut seen = Vec::new();
        scan_with(&rp, &mut |d, t| seen.push((d, t)));
        assert_eq!(seen.last(), Some(&(6, 6)), "4 top-level entries + 1 inside Group, plus not-a-pack: {seen:?}");
        assert!(seen.iter().all(|&(_, t)| t == 6), "the total is known from the first push and never grows: {seen:?}");
        let written = std::fs::read(dir.join("options.txt")).unwrap();
        assert_eq!(read_order(&decode(&written).0), vec!["Alpha", "Gamma", "Group/Delta"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
