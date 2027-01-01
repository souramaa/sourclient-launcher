//! The Screenshots tab: its actions and the catalogue of shots.
//!
//! `screenshots.list` answers at once, then pushes `screenshots` (every shot
//! and source) and `screenshots.thumbs` in ~250 ms batches. **The page only ever names a shot by id**;
//! open / reveal / copy / trash look it up in the last scan, so no request can point one of these at
//! an arbitrary path. Ids, source keys and thumbnail names are the SHA-1 of the lowercased real path, first
//! 10 bytes - the form existing installs already use, so the page's stored filters and the thumbnail cache
//! on disk keep matching.
//!
//! Images go through WIC (built into Windows): PNG decode, Fant downscale, JPEG at quality 0.84.
//! Delete is the Recycle Bin or nothing: a drive with no Recycle Bin is refused up front rather than
//! silently hard-deleted.

use crate::state::StateHub;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// Longest side of a thumbnail.
const THUMB_MAX: u32 = 384;

#[derive(Clone, Debug)]
pub struct Source {
    pub key: String,
    pub label: String,
    /// The folder as first seen, as a plain path.
    pub folder: String,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub id: String,
    pub name: String,
    pub file: String,
    pub source: String,
    pub modified_ms: i64,
    pub bytes: u64,
    pub width: i32,
    pub height: i32,
}

#[derive(Default)]
pub struct Shots {
    by_id: Mutex<Arc<HashMap<String, Shot>>>,
    generation: Arc<AtomicU64>,
    scanner: Mutex<Option<Sender<()>>>,
    /// When a scan was asked for and has not pushed yet: its push is on the way. Trusted for 20 s only, so a scan
    /// that died can never stop the next request from scanning.
    scanning: Mutex<Option<Instant>>,
    /// The last scan's push and when it was made, kept only when it needed no thumbnails (a later thumbnail push
    /// would otherwise be undone by sending it again). See `list_or_scan`.
    fresh: Mutex<Option<(Instant, Value)>>,
}

/// How long a scan's answer is handed out again instead of scanning the folders once more.
const FRESH: Duration = Duration::from_secs(10);

/// Start the folder scan at process start, before the page exists, so Home has its screenshots as
/// soon as it opens. The push waits in the PushQueue.
pub fn prefetch(app: &AppHandle) {
    request_scan(app);
}

/// `screenshots.list`: a scan already on its way answers it; a scan finished under `FRESH` ago is sent again;
/// otherwise a new scan.
fn list_or_scan(app: &AppHandle) {
    let shots = app.state::<Shots>();
    if shots.scanning.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
        return;
    }
    let fresh = shots.fresh.lock().unwrap().clone();
    if let Some((_, payload)) = fresh.filter(|(at, _)| at.elapsed() < FRESH) {
        push(app, payload);
        return;
    }
    request_scan(app);
}

// ---------------------------------------------------------------------------------------------
// Actions

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    let answer = match action {
        "screenshots.list" => {
            list_or_scan(app);
            ok()
        }
        "screenshots.addFolder" => {
            let app = app.clone();
            std::thread::spawn(move || add_folder(&app));
            ok()
        }
        "screenshots.removeFolder" => {
            let path = text(request.get("path"));
            let mut folders = folders(app);
            let before = folders.len();
            folders.retain(|f| !same_folder(f, &path));
            if folders.len() != before {
                save_folders(app, folders).await;
            }
            request_scan(app);
            ok()
        }
        "screenshots.open" => with_shot(app, request, |app, shot| {
            let app = app.clone();
            std::thread::spawn(move || {
                if let Err(e) = win::open(&shot.file) {
                    toast(&app, &format!("Could not open the screenshot: {e}"));
                }
            });
        }),
        "screenshots.reveal" => with_shot(app, request, |app, shot| {
            if let Err(e) = reveal(Path::new(&shot.file)) {
                toast(app, &format!("Could not open the folder: {e}"));
            }
        }),
        "screenshots.copy" => match lookup(app, request) {
            Some(shot) => handle_copy_one(app, shot),
            None => refused("That screenshot is not there any more. Press Refresh."),
        },
        // One action, not copy then trash from the page: the clipboard holds decoded pixels, so the
        // file can go to the Recycle Bin straight after and the paste still works.
        "screenshots.copyTrash" => with_shot(app, request, |app, shot| {
            let app = app.clone();
            std::thread::spawn(move || {
                match win::copy_image(&shot.file) {
                    Ok(()) => {}
                    Err(Unreadable) => return toast(&app, "That screenshot could not be read. Nothing was deleted."),
                    Err(Failed(e)) => return toast(&app, &format!("Could not copy the image, so nothing was deleted: {e}")),
                }
                if win::recycle(&shot.file).is_err() {
                    return toast(&app, &format!("Copied {}, but Windows would not move it to the Recycle Bin.", shot.name));
                }
                forget(&app, &shot.id);
                request_scan(&app);
                toast(&app, &format!("Copied {} and moved it to the Recycle Bin", shot.name));
            });
        }),
        "screenshots.trash" => {
            let Some(shot) = lookup(app, request) else {
                return Some(refused("That screenshot is not there any more. Press Refresh."));
            };
            if let Err(why) = win::recycle(&shot.file) {
                return Some(refused(&match why {
                    RecycleError::NoBin => "This drive has no Recycle Bin. Nothing was deleted.".to_string(),
                    RecycleError::Refused => format!("Windows would not move {} to the Recycle Bin.", shot.name),
                }));
            }
            forget(app, &shot.id);
            request_scan(app);
            Ok(json!({ "ok": true, "message": format!("{} moved to the Recycle Bin", shot.name) }).to_string())
        }
        // Select mode, Copy: the files themselves go on the clipboard, so a paste into Explorer,
        // Discord or a chat sends every one. One picked keeps the plain picture copy, which pastes anywhere.
        "screenshots.copyMany" => {
            let shots = picked(app, request);
            if shots.is_empty() {
                return Some(refused("Those screenshots are not there any more. Press Refresh."));
            }
            if shots.len() == 1 {
                return Some(handle_copy_one(app, shots.into_iter().next().unwrap()));
            }
            let files: Vec<String> = shots.iter().map(|s| s.file.clone()).collect();
            let app = app.clone();
            std::thread::spawn(move || match win::copy_files(&files) {
                Ok(()) => toast(&app, &format!("Copied {} screenshots. Paste them into a folder or a chat.", files.len())),
                Err(Unreadable) => toast(&app, "Those screenshots could not be read."),
                Err(Failed(e)) => toast(&app, &format!("Could not copy the screenshots: {e}")),
            });
            ok()
        }
        // Select mode, Save to folder: copies (never moves) the picked files into a folder the player picks. A name
        // already there gets " (2)", " (3)"... rather than overwriting.
        "screenshots.export" => {
            let shots = picked(app, request);
            if shots.is_empty() {
                return Some(refused("Those screenshots are not there any more. Press Refresh."));
            }
            let app = app.clone();
            std::thread::spawn(move || {
                let owner = crate::shots::owner(&app);
                let dir = match win::pick_folder_titled(owner, "Save screenshots to") {
                    Ok(Some(d)) => d,
                    Ok(None) => return,
                    Err(e) => return toast(&app, &format!("Could not open the folder picker: {e}")),
                };
                let (mut done, mut failed) = (0usize, 0usize);
                for s in &shots {
                    let to = free_name(Path::new(&dir), &s.name);
                    if std::fs::copy(&s.file, &to).is_ok() { done += 1 } else { failed += 1 }
                }
                let mut m = format!("Saved {done} screenshot{} to {}", if done == 1 { "" } else { "s" }, Path::new(&dir).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(dir.clone()));
                if failed > 0 {
                    m.push_str(&format!(". {failed} could not be copied."));
                }
                toast(&app, &m);
            });
            ok()
        }
        // Select mode on the Screenshots page: many at once, ONE rescan at the end rather than
        // one per file. Answers with the ids that really went, so the page drops only those.
        "screenshots.trashMany" => {
            let ids: Vec<String> = match request.get("ids") {
                Some(Value::Array(a)) => a.iter().map(|v| text(Some(v))).collect(),
                _ => Vec::new(),
            };
            let index = app.state::<Shots>().by_id.lock().unwrap().clone();
            let (mut gone, mut failed) = (Vec::new(), 0usize);
            for id in ids {
                let Some(shot) = index.get(&id).filter(|s| Path::new(&s.file).is_file()) else { continue };
                if win::recycle(&shot.file).is_ok() {
                    forget(app, &shot.id);
                    gone.push(id);
                } else {
                    failed += 1;
                }
            }
            if !gone.is_empty() {
                request_scan(app);
            }
            let n = gone.len();
            let mut message = format!("Moved {n} screenshot{} to the Recycle Bin", if n == 1 { "" } else { "s" });
            if failed > 0 {
                message.push_str(&format!(". Windows would not move {failed} of them."));
            }
            Ok(json!({ "ok": true, "gone": gone, "message": message }).to_string())
        }
        _ => return None,
    };
    Some(answer)
}

pub enum CopyError {
    Unreadable,
    Failed(String),
}
use CopyError::{Failed, Unreadable};

pub enum RecycleError {
    NoBin,
    Refused,
}

fn handle_copy_one(app: &AppHandle, shot: Shot) -> Result<String, String> {
    let app = app.clone();
    std::thread::spawn(move || match win::copy_image(&shot.file) {
        Ok(()) => toast(&app, &format!("Copied {} to the clipboard", shot.name)),
        Err(Unreadable) => toast(&app, "That screenshot could not be read."),
        Err(Failed(e)) => toast(&app, &format!("Could not copy the image: {e}")),
    });
    ok()
}

/// The shots named by `ids` that are still on disk, in the order given.
fn picked(app: &AppHandle, request: &Value) -> Vec<Shot> {
    let index = app.state::<Shots>().by_id.lock().unwrap().clone();
    match request.get("ids") {
        Some(Value::Array(a)) => a.iter().filter_map(|v| index.get(&text(Some(v))).filter(|s| Path::new(&s.file).is_file()).cloned()).collect(),
        _ => Vec::new(),
    }
}

/// `dir/name`, or `dir/stem (2).ext`, `(3)`... when that is taken.
pub fn free_name(dir: &Path, name: &str) -> std::path::PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.to_string());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|c| !c.exists()).unwrap()
}

fn ok() -> Result<String, String> {
    Ok(json!({ "ok": true }).to_string())
}

fn refused(message: &str) -> Result<String, String> {
    Ok(json!({ "ok": false, "error": message }).to_string())
}

fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn lookup(app: &AppHandle, request: &Value) -> Option<Shot> {
    let index = app.state::<Shots>().by_id.lock().unwrap().clone();
    let shot = index.get(&text(request.get("id")))?.clone();
    Path::new(&shot.file).is_file().then_some(shot)
}

fn with_shot(app: &AppHandle, request: &Value, action: impl FnOnce(&AppHandle, Shot)) -> Result<String, String> {
    match lookup(app, request) {
        Some(shot) => {
            action(app, shot);
            ok()
        }
        None => refused("That screenshot is not there any more. Press Refresh."),
    }
}

fn forget(app: &AppHandle, id: &str) {
    let shots = app.state::<Shots>();
    let mut index = shots.by_id.lock().unwrap();
    let mut copy = (**index).clone();
    copy.remove(id);
    *index = Arc::new(copy);
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn toast(app: &AppHandle, message: &str) {
    push(app, json!({ "type": "toast", "message": message }));
}

fn folders(app: &AppHandle) -> Vec<String> {
    let raw = app.state::<StateHub>().get(&["settings", "screenshotFolders"]);
    raw.as_ref()
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The Mac folder picker ends a path with "/", and the page is sent it without: compared as text, Remove found nothing.
fn same_folder(a: &str, b: &str) -> bool {
    eq_ignore_case(&crate::launch::jpath(a), &crate::launch::jpath(b))
}

async fn save_folders(app: &AppHandle, folders: Vec<String>) {
    if let Err(e) = crate::actions::set(app, &["settings", "screenshotFolders"], json!(folders)).await {
        slog!("[shots] could not save the folder list: {e}");
    }
}

/// Explorer's folder picker, then it lists like any other.
/// A Minecraft folder was picked instead of the `screenshots` folder inside it: use the one inside.
fn screenshots_in(picked: String) -> String {
    let inner = Path::new(&picked).join("screenshots");
    let has_png = std::fs::read_dir(&picked).is_ok_and(|rd| rd.filter_map(Result::ok).any(|e| java_lower(&e.file_name().to_string_lossy()).ends_with(".png")));
    if !has_png && inner.is_dir() { inner.to_string_lossy().into_owned() } else { picked }
}

fn add_folder(app: &AppHandle) {
    let owner = crate::shots::owner(&app);
    slog!("[shots] folder picker opening (owner {owner:#x})");
    let result = win::pick_folder(owner);
    slog!("[shots] folder picker closed: {}", match &result { Ok(Some(_)) => "picked", Ok(None) => "cancelled", Err(_) => "failed" });
    let picked = match result {
        Ok(Some(path)) => screenshots_in(path),
        Ok(None) => return,
        Err(e) => return toast(app, &format!("Could not open the folder picker: {e}")),
    };
    let mut folders = folders(app);
    if !folders.iter().any(|f| same_folder(f, &picked)) {
        folders.push(picked.clone());
        // A plain thread (the picker is modal), so blocking on the save is safe here - never inside
        // `handle`, which runs on the async runtime (that deadlocked removeFolder once).
        tauri::async_runtime::block_on(save_folders(app, folders));
    }
    let name = Path::new(&picked).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| picked.clone());
    // The page shows a "loading" popup until the list and its thumbnails land.
    let key = real_path(&crate::launch::jpath(&picked)).map(|real| hash(&java_lower(&real)));
    push(app, json!({ "type": "screenshots.adding", "name": name, "path": picked, "key": key }));
    request_scan(app);
}

// ---------------------------------------------------------------------------------------------
// Scanning (one scanner thread; queued requests collapse into one scan)

fn request_scan(app: &AppHandle) {
    let shots = app.state::<Shots>();
    *shots.scanning.lock().unwrap() = Some(Instant::now());
    let mut scanner = shots.scanner.lock().unwrap();
    if let Some(tx) = scanner.as_ref() {
        if tx.send(()).is_ok() {
            return;
        }
    }
    let (tx, rx) = channel::<()>();
    let handle = app.clone();
    std::thread::Builder::new()
        .name("sour-shots-scan".into())
        .spawn(move || {
            win::low_priority();
            while rx.recv().is_ok() {
                while rx.try_recv().is_ok() {}
                scan(&handle);
            }
        })
        .ok();
    let _ = tx.send(());
    *scanner = Some(tx);
}

pub struct Inputs {
    pub data_dir: String,
    pub profile_names: Vec<String>,
    pub minecraft_dir: Option<String>,
    pub custom: Vec<String>,
}

fn inputs(app: &AppHandle) -> Inputs {
    let hub = app.state::<StateHub>();
    let data = hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let data_dir = if data.trim().is_empty() {
        // Settings.getDataDirectory: user.home + "/SourClientData".
        format!("{}/SourClientData", crate::install::home().display())
    } else {
        data
    };
    let profile_names = hub
        .get(&["profiles"])
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    // The vanilla launcher's game folder: %APPDATA%\.minecraft on Windows, ~/.minecraft on Linux.
    #[cfg(windows)]
    let minecraft_dir = std::env::var("APPDATA").ok().filter(|a| !a.trim().is_empty()).map(|a| format!("{a}\\.minecraft"));
    #[cfg(target_os = "macos")]
    let minecraft_dir = std::env::var("HOME").ok().filter(|a| !a.trim().is_empty()).map(|_| crate::install::vanilla_minecraft_dir().display().to_string());
    #[cfg(not(any(windows, target_os = "macos")))]
    let minecraft_dir = std::env::var("HOME").ok().filter(|a| !a.trim().is_empty()).map(|a| format!("{a}/.minecraft"));
    Inputs { data_dir, profile_names, minecraft_dir, custom: folders(app) }
}

/// The `screenshots` push. `cache` is where thumbnails live.
pub fn catalogue(inp: &Inputs) -> (Vec<Source>, Vec<Shot>, Value) {
    let sources = discover(inp);
    let shots = list(&sources);
    let cache = thumb_cache(&inp.data_dir);
    let items: Vec<Value> = shots
        .iter()
        .map(|shot| {
            let mut row = json!({
                "id": shot.id, "name": shot.name, "src": shot.source, "t": shot.modified_ms,
                "bytes": shot.bytes, "w": shot.width, "h": shot.height,
                "url": file_uri(&shot.file), "path": shot.file,
            });
            let thumb = thumb_path(&cache, shot);
            if Path::new(&thumb).is_file() {
                row["thumb"] = json!(file_uri(&thumb));
            }
            row
        })
        .collect();
    let source_rows: Vec<Value> = sources
        .iter()
        .map(|source| {
            let mut row = json!({ "key": source.key, "label": source.label, "path": source.folder });
            // One the player added: the page offers to take it off the list again.
            for folder in &inp.custom {
                if eq_ignore_case(&crate::launch::jpath(folder), &source.folder) {
                    row["custom"] = json!(true);
                    row["customPath"] = json!(crate::launch::jpath(folder));
                }
            }
            row
        })
        .collect();
    let payload = json!({ "type": "screenshots", "items": items, "sources": source_rows });
    (sources, shots, payload)
}

fn scan(app: &AppHandle) {
    let shots_state = app.state::<Shots>();
    let gen = shots_state.generation.fetch_add(1, AtomicOrdering::SeqCst) + 1;
    let inp = inputs(app);
    let (sources, shots, payload) = catalogue(&inp);
    let cache = thumb_cache(&inp.data_dir);
    // The asset protocol only serves allowed folders; a folder the player added on another drive is
    // outside the static $HOME scope.
    let scope = app.asset_protocol_scope();
    for source in &sources {
        let _ = scope.allow_directory(&source.folder, false);
    }
    let _ = scope.allow_directory(&cache, false);

    let need: Vec<Shot> = shots.iter().filter(|s| !Path::new(&thumb_path(&cache, s)).is_file()).cloned().collect();
    *shots_state.by_id.lock().unwrap() = Arc::new(shots.iter().map(|s| (s.id.clone(), s.clone())).collect());
    *shots_state.fresh.lock().unwrap() = need.is_empty().then(|| (Instant::now(), payload.clone()));
    push(app, payload);
    *shots_state.scanning.lock().unwrap() = None;
    crate::timing::line(&format!("screenshots scan pushed ({} shot(s))", shots.len()));
    slog!("[shots] {} in {} folder(s), {} thumbnail(s) to make", shots.len(), sources.len(), need.len());
    if need.is_empty() {
        prune_thumbs(&cache, &shots);
    } else {
        make_thumbs(app, gen, cache, need, shots);
    }
}

/// Two low-priority workers, newest first, pushed in batches of ~250 ms. A newer scan stops them.
fn make_thumbs(app: &AppHandle, gen: u64, cache: String, todo: Vec<Shot>, all: Vec<Shot>) {
    let generation = app.state::<Shots>().generation.clone();
    let queue = Arc::new(Mutex::new(VecDeque::from(todo)));
    let batch = Arc::new(Mutex::new((serde_json::Map::new(), Instant::now())));
    let workers = Arc::new(AtomicU64::new(2));
    let all = Arc::new(all);
    for i in 0..2 {
        let (app, generation, queue, batch, workers, all, cache) =
            (app.clone(), generation.clone(), queue.clone(), batch.clone(), workers.clone(), all.clone(), cache.clone());
        let _ = std::thread::Builder::new().name(format!("sour-shots-thumb-{i}")).spawn(move || {
            win::low_priority();
            win::com_init();
            loop {
                let next = queue.lock().unwrap().pop_front();
                let current = generation.load(AtomicOrdering::SeqCst) == gen;
                let Some(shot) = next.filter(|_| current) else { break };
                let made = ensure_thumb(&cache, &shot);
                let mut guard = batch.lock().unwrap();
                if let Some(thumb) = made {
                    guard.0.insert(shot.id.clone(), json!(file_uri(&thumb)));
                }
                let last = queue.lock().unwrap().is_empty();
                if (last || guard.1.elapsed() > Duration::from_millis(250)) && !guard.0.is_empty()
                    && generation.load(AtomicOrdering::SeqCst) == gen
                {
                    let thumbs = std::mem::take(&mut guard.0);
                    guard.1 = Instant::now();
                    push(&app, json!({ "type": "screenshots.thumbs", "thumbs": thumbs }));
                }
            }
            // The last worker out flushes what is left and prunes, if this scan is still current.
            if workers.fetch_sub(1, AtomicOrdering::SeqCst) == 1 && generation.load(AtomicOrdering::SeqCst) == gen {
                let thumbs = std::mem::take(&mut batch.lock().unwrap().0);
                if !thumbs.is_empty() {
                    push(&app, json!({ "type": "screenshots.thumbs", "thumbs": thumbs }));
                }
                prune_thumbs(&cache, &all);
            }
        });
    }
}

// ---------------------------------------------------------------------------------------------
// The catalogue, pure enough to test

/// Every screenshots folder that exists, de-duplicated by real path: the instances (sorted
/// case-insensitively, labelled by profile), `.minecraft`, then the folders the player added.
pub fn discover(inp: &Inputs) -> Vec<Source> {
    let mut profile_by_folder: Vec<(String, String)> = Vec::new();
    for name in &inp.profile_names {
        let key = java_lower(&crate::launch::safe(name));
        if !profile_by_folder.iter().any(|(k, _)| *k == key) {
            profile_by_folder.push((key, name.clone()));
        }
    }
    let mut labels: Vec<(String, Vec<String>, String)> = Vec::new(); // real, labels, first seen
    let instances = crate::launch::jpath(&format!("{}\\instances", crate::launch::jpath(&inp.data_dir)));
    let mut dirs: Vec<String> = std::fs::read_dir(&instances)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    dirs.sort_by(|a, b| compare_ignore_case(a, b));
    for dir in dirs {
        let lower = java_lower(&dir);
        let label = profile_by_folder.iter().find(|(k, _)| *k == lower).map(|(_, n)| n.clone()).unwrap_or_else(|| dir.clone());
        add(&crate::launch::jpath(&format!("{instances}\\{dir}\\screenshots")), &label, &mut labels);
    }
    if let Some(mc) = &inp.minecraft_dir {
        add(&crate::launch::jpath(&format!("{}\\screenshots", crate::launch::jpath(mc))), ".minecraft", &mut labels);
    }
    for extra in &inp.custom {
        let extra = crate::launch::jpath(extra);
        // Every game calls its folder "screenshots", so the folder around it is the name that tells them apart.
        let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
        let own = named(Path::new(&extra));
        let label = own.clone().filter(|n| !n.eq_ignore_ascii_case("screenshots"))
            .or_else(|| Path::new(&extra).parent().and_then(named))
            .or(own)
            .unwrap_or_else(|| extra.clone());
        add(&extra, &label, &mut labels);
    }
    labels
        .into_iter()
        .map(|(real, parts, first)| Source { key: hash(&java_lower(&real)), label: parts.join(" \u{b7} "), folder: first })
        .collect()
}

fn add(folder: &str, label: &str, labels: &mut Vec<(String, Vec<String>, String)>) {
    if !Path::new(folder).is_dir() {
        return;
    }
    let Some(real) = real_path(folder) else { return }; // a dangling junction lists nothing
    match labels.iter_mut().find(|(r, _, _)| *r == real) {
        Some((_, parts, _)) => {
            if !parts.iter().any(|p| p == label) {
                parts.push(label.to_string());
            }
        }
        None => labels.push((real, vec![label.to_string()], folder.to_string())),
    }
}

/// Every `.png` directly in the folders, newest first. One bad file never stops the rest.
pub fn list(sources: &[Source]) -> Vec<Shot> {
    let mut shots = Vec::new();
    let mut seen = HashSet::new();
    for source in sources {
        let Ok(rd) = std::fs::read_dir(&source.folder) else { continue };
        for entry in rd.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !java_lower(&name).ends_with(".png") {
                continue;
            }
            let file = crate::launch::jpath(&format!("{}\\{}", source.folder, name));
            let Ok(meta) = std::fs::metadata(&file) else { continue };
            if !meta.is_file() {
                continue;
            }
            let Some(real) = real_path(&file).map(|r| java_lower(&r)) else { continue };
            if !seen.insert(real.clone()) {
                continue;
            }
            let modified_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let (width, height) = png_size(&file);
            shots.push(Shot { id: hash(&real), name, file, source: source.key.clone(), modified_ms, bytes: meta.len(), width, height });
        }
    }
    shots.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    shots
}

/// Width and height from the IHDR chunk (bytes 16-23) without decoding. (0, 0) when not a PNG.
pub fn png_size(file: &str) -> (i32, i32) {
    use std::io::Read;
    let mut head = [0u8; 24];
    let read = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head));
    if read.is_err() || head[0] != 0x89 || &head[1..4] != b"PNG" || &head[12..16] != b"IHDR" {
        return (0, 0);
    }
    let int = |at: usize| i32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    (int(16), int(20))
}

fn thumb_cache(data_dir: &str) -> String {
    crate::launch::jpath(&format!("{data_dir}\\cache\\screenshot-thumbs"))
}

/// Keyed by path, size and mtime, so an edited file re-thumbs.
pub fn thumb_path(cache: &str, shot: &Shot) -> String {
    crate::launch::jpath(&format!("{cache}\\{}.jpg", hash(&format!("{}|{}|{}", shot.id, shot.bytes, shot.modified_ms))))
}

/// The thumbnail, made if it is not cached yet. Written to a temp name and renamed, so a
/// half-written JPEG is never served. None when the image cannot be decoded.
fn ensure_thumb(cache: &str, shot: &Shot) -> Option<String> {
    let target = thumb_path(cache, shot);
    if Path::new(&target).is_file() {
        return Some(target);
    }
    std::fs::create_dir_all(cache).ok()?;
    let temp = format!("{target}.tmp");
    match win::thumbnail(&shot.file, &temp, THUMB_MAX) {
        Ok(()) => std::fs::rename(&temp, &target).ok().map(|_| target),
        Err(_) => {
            let _ = std::fs::remove_file(&temp);
            None
        }
    }
}

/// Remove cached thumbnails no current shot points at. Only ever touches our own cache dir.
fn prune_thumbs(cache: &str, shots: &[Shot]) {
    let keep: HashSet<String> = shots
        .iter()
        .filter_map(|s| Path::new(&thumb_path(cache, s)).file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let Ok(rd) = std::fs::read_dir(cache) else { return };
    for entry in rd.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if (name.ends_with(".jpg") || name.ends_with(".tmp")) && !keep.contains(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The real path: junctions and symlinks followed, without the `\\?\` prefix.
fn real_path(path: &str) -> Option<String> {
    let real = std::fs::canonicalize(path).ok()?;
    let text = real.to_string_lossy().into_owned();
    Some(if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        text.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(text)
    })
}

/// `String.toLowerCase(Locale.ROOT)`.
fn java_lower(text: &str) -> String {
    text.to_lowercase()
}

/// `String.compareToIgnoreCase`: per UTF-16 unit, `toLowerCase(toUpperCase(c))`.
pub fn compare_ignore_case(a: &str, b: &str) -> Ordering {
    let fold = |u: u16| -> u32 {
        match char::from_u32(u as u32) {
            Some(c) => {
                let up = c.to_uppercase().next().filter(|_| c.to_uppercase().count() == 1).unwrap_or(c);
                let low = up.to_lowercase().next().filter(|_| up.to_lowercase().count() == 1).unwrap_or(up);
                low as u32
            }
            None => u as u32,
        }
    };
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    for (x, y) in a.iter().zip(b.iter()) {
        if x != y {
            let (fx, fy) = (fold(*x), fold(*y));
            if fx != fy {
                return fx.cmp(&fy);
            }
        }
    }
    a.len().cmp(&b.len())
}

fn eq_ignore_case(a: &str, b: &str) -> bool {
    compare_ignore_case(a, b) == Ordering::Equal
}

/// A `file:` URI for a path: `file:///C:/a%20b/x.png`, quoting the characters a URI path may not hold raw
/// (non-ASCII letters stay as they are).
pub fn file_uri(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    // A Unix path already starts at "/": file:// + /home/a.png, not file:/// + it.
    #[cfg(not(windows))]
    let (mut out, rest) = (String::from("file://"), slashed);
    #[cfg(windows)]
    let (mut out, rest) = match slashed.strip_prefix("//") {
        Some(unc) => (String::from("file://"), unc.to_string()),
        None => (String::from("file:///"), slashed),
    };
    for c in rest.chars() {
        let keep = c.is_ascii_alphanumeric()
            || "-_.!~*'(),;:$&+=/@".contains(c)
            || (!c.is_ascii() && !c.is_whitespace() && !c.is_control());
        if keep {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// SHA-1 of the UTF-8 text, first 10 bytes as hex.
pub fn hash(text: &str) -> String {
    sha1(text.as_bytes())[..10].iter().map(|b| format!("{b:02x}")).collect()
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        h = [h[0].wrapping_add(a), h[1].wrapping_add(b), h[2].wrapping_add(c), h[3].wrapping_add(d), h[4].wrapping_add(e)];
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Windows: WIC, clipboard, Recycle Bin, folder picker, open

/// Off Windows the same calls live in `unixdesk` (xdg-open, zenity/kdialog, wl-copy/xclip, the freedesktop Trash).
#[cfg(not(windows))]
pub(crate) use crate::unixdesk as win;

/// Show `path` selected in the file manager: Explorer's `/select,` on Windows; on Linux the freedesktop
/// FileManager1.ShowItems call (Nautilus, Dolphin, Nemo, Thunar, Caja), else just its folder.
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Quotes round the path only: `arg` quotes the whole "/select,C:\Users\<name>\..." when it has a space, and
        // Explorer then opens Documents.
        std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let uri = file_uri(&path.to_string_lossy());
        let shown = std::process::Command::new("dbus-send")
            .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "--type=method_call", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
            .arg(format!("array:string:{uri}"))
            .arg("string:")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if shown {
            return Ok(());
        }
        let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
        crate::unixdesk::open_folder(&folder.to_string_lossy())
    }
}

/// The main window as a dialog owner: its HWND on Windows, 0 (no owner) elsewhere.
pub(crate) fn owner(app: &tauri::AppHandle) -> isize {
    #[cfg(windows)]
    {
        use tauri::Manager;
        app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        0
    }
}

#[cfg(windows)]
pub(crate) mod win {
    use super::{CopyError, RecycleError};
    use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{GlobalFree, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND};
    use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_DIB;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn com_init() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    pub fn low_priority() {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
        }
    }

    fn factory() -> windows::core::Result<IWICImagingFactory> {
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
    }

    /// Decode, optionally scale to fit `max` (Fant), and convert to 24-bit BGR.
    fn decode(path: &str, max: Option<u32>) -> windows::core::Result<(IWICImagingFactory, IWICBitmapSource, u32, u32)> {
        unsafe {
            let wic = factory()?;
            let decoder = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h)?;
            let mut source: IWICBitmapSource = frame.cast()?;
            if let Some(max) = max {
                // k = min(1, max / longest side), rounded.
                let k = (max as f64 / w.max(h) as f64).min(1.0);
                let (tw, th) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
                if (tw, th) != (w, h) {
                    let scaler = wic.CreateBitmapScaler()?;
                    scaler.Initialize(&source, tw, th, WICBitmapInterpolationModeFant)?;
                    source = scaler.cast()?;
                    (w, h) = (tw, th);
                }
            }
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(&source, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            Ok((wic, converter.cast()?, w, h))
        }
    }

    pub fn thumbnail(path: &str, out: &str, max: u32) -> windows::core::Result<()> {
        unsafe {
            let (wic, source, w, h) = decode(path, Some(max))?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(out), GENERIC_WRITE.0)?;
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame: Option<IWICBitmapFrameEncode> = None;
            let mut bag: Option<IPropertyBag2> = None;
            encoder.CreateNewFrame(&mut frame, &mut bag)?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            if let Some(bag) = &bag {
                let mut name: Vec<u16> = "ImageQuality".encode_utf16().chain(Some(0)).collect();
                let option = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
                use windows::Win32::System::Variant::{VARIANT, VT_R4};
                let mut value = VARIANT::default();
                (*value.Anonymous.Anonymous).vt = VT_R4;
                (*value.Anonymous.Anonymous).Anonymous.fltVal = 0.84;
                bag.Write(1, &option, &value)?;
            }
            frame.Initialize(bag.as_ref())?;
            frame.SetSize(w, h)?;
            let mut format = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&source, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()?;
            stream.Commit(STGC_DEFAULT)?;
            Ok(())
        }
    }

    /// The whole image on the clipboard as a 24-bit DIB, which every app that pastes pictures reads.
    pub fn copy_image(path: &str) -> Result<(), CopyError> {
        com_init();
        let (_, source, w, h) = decode(path, None).map_err(|_| CopyError::Unreadable)?;
        let stride = (w * 3 + 3) & !3;
        let mut pixels = vec![0u8; (stride * h) as usize];
        unsafe { source.CopyPixels(std::ptr::null(), stride, &mut pixels) }.map_err(|_| CopyError::Unreadable)?;
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32, // positive = bottom-up, the form every reader accepts
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB.0,
            biSizeImage: stride * h,
            ..Default::default()
        };
        let head = std::mem::size_of::<BITMAPINFOHEADER>();
        let fail = |e: windows::core::Error| CopyError::Failed(e.message().to_string());
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, head + pixels.len()).map_err(fail)?;
            let base = GlobalLock(memory) as *mut u8;
            if base.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(CopyError::Failed("out of memory".into()));
            }
            std::ptr::copy_nonoverlapping(&header as *const _ as *const u8, base, head);
            for row in 0..h as usize {
                let from = &pixels[row * stride as usize..(row + 1) * stride as usize];
                let to = base.add(head + (h as usize - 1 - row) * stride as usize);
                std::ptr::copy_nonoverlapping(from.as_ptr(), to, stride as usize);
            }
            let _ = GlobalUnlock(memory);
            let mut opened = OpenClipboard(None);
            for _ in 0..10 {
                if opened.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
                opened = OpenClipboard(None);
            }
            if let Err(e) = opened {
                let _ = GlobalFree(Some(memory));
                return Err(fail(e));
            }
            let _ = EmptyClipboard();
            let set = SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(memory.0)));
            let _ = CloseClipboard();
            if let Err(e) = set {
                let _ = GlobalFree(Some(memory));
                return Err(fail(e));
            }
        }
        Ok(())
    }

    /// The Recycle Bin or nothing. A drive without one is refused rather than hard-deleted.
    pub fn recycle(path: &str) -> Result<(), RecycleError> {
        let root: String = std::path::Path::new(path)
            .ancestors()
            .last()
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default();
        unsafe {
            let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            if SHQueryRecycleBinW(&HSTRING::from(root), &mut info).is_err() {
                return Err(RecycleError::NoBin);
            }
            let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
            let mut op = SHFILEOPSTRUCTW {
                wFunc: FO_DELETE,
                pFrom: PCWSTR(from.as_ptr()),
                fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
                ..Default::default()
            };
            if SHFileOperationW(&mut op) != 0 || op.fAnyOperationsAborted.as_bool() || std::path::Path::new(path).exists() {
                return Err(RecycleError::Refused);
            }
        }
        Ok(())
    }

    pub fn open(path: &str) -> Result<(), String> {
        let code = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL) };
        if code.0 as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute error {}", code.0 as isize))
        }
    }

    /// Explorer's own file picker for one file of `exts` (`NativeFileDialog.open`). Ok(None) when cancelled.
    pub fn pick_file(owner: isize, title: &str, start_in: Option<&str>, exts: &[&str]) -> Result<Option<String>, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
            let options = dialog.GetOptions().map_err(|e| e.message().to_string())?;
            dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).map_err(|e| e.message().to_string())?;
            let _ = dialog.SetTitle(&HSTRING::from(title));
            let pattern = HSTRING::from(exts.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";"));
            let label = HSTRING::from(exts.join(", "));
            let spec = [windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
            let _ = dialog.SetFileTypes(&spec);
            if let Some(dir) = start_in {
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir), None) {
                    let _ = dialog.SetFolder(&item);
                }
            }
            let parent = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(e) = dialog.Show(parent) {
                if e.code().0 as u32 == 0x8007_04C7 {
                    return Ok(None);
                }
                return Err(format!("{} ({:#010x})", e.message(), e.code().0 as u32));
            }
            let item = dialog.GetResult().map_err(|e| e.message().to_string())?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message().to_string())?;
            let path = name.to_string().map_err(|e| e.to_string())?;
            CoTaskMemFree(Some(name.0 as *const _));
            Ok(Some(path))
        }
    }

    /// Explorer's own Save As box. Ok(None) when cancelled.
    pub fn save_file(owner: isize, title: &str, name: &str, start_in: Option<&str>, ext: &str, label: &str) -> Result<Option<String>, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
            let options = dialog.GetOptions().map_err(|e| e.message().to_string())?;
            dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT).map_err(|e| e.message().to_string())?;
            let _ = dialog.SetTitle(&HSTRING::from(title));
            let pattern = HSTRING::from(format!("*.{ext}"));
            let label = HSTRING::from(label);
            let spec = [windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
            let _ = dialog.SetFileTypes(&spec);
            let _ = dialog.SetDefaultExtension(&HSTRING::from(ext));
            let _ = dialog.SetFileName(&HSTRING::from(name));
            if let Some(dir) = start_in {
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir), None) {
                    let _ = dialog.SetFolder(&item);
                }
            }
            let parent = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(e) = dialog.Show(parent) {
                if e.code().0 as u32 == 0x8007_04C7 {
                    return Ok(None);
                }
                return Err(format!("{} ({:#010x})", e.message(), e.code().0 as u32));
            }
            let item = dialog.GetResult().map_err(|e| e.message().to_string())?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message().to_string())?;
            let path = name.to_string().map_err(|e| e.to_string())?;
            CoTaskMemFree(Some(name.0 as *const _));
            Ok(Some(path))
        }
    }

    /// Files on the clipboard as Explorer puts them (CF_HDROP): a paste into a folder copies them, a paste into a
    /// chat attaches them.
    pub fn copy_files(files: &[String]) -> Result<(), CopyError> {
        use windows::Win32::System::Ole::CF_HDROP;
        let head = std::mem::size_of::<DROPFILES>();
        let mut list: Vec<u16> = Vec::new();
        for f in files {
            list.extend(f.encode_utf16());
            list.push(0);
        }
        list.push(0);
        let fail = |e: windows::core::Error| CopyError::Failed(e.message().to_string());
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, head + list.len() * 2).map_err(fail)?;
            let base = GlobalLock(memory) as *mut u8;
            if base.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(CopyError::Failed("out of memory".into()));
            }
            let drop = DROPFILES { pFiles: head as u32, fWide: true.into(), ..Default::default() };
            std::ptr::copy_nonoverlapping(&drop as *const _ as *const u8, base, head);
            std::ptr::copy_nonoverlapping(list.as_ptr() as *const u8, base.add(head), list.len() * 2);
            let _ = GlobalUnlock(memory);
            let mut opened = OpenClipboard(None);
            for _ in 0..10 {
                if opened.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
                opened = OpenClipboard(None);
            }
            if let Err(e) = opened {
                let _ = GlobalFree(Some(memory));
                return Err(fail(e));
            }
            let _ = EmptyClipboard();
            let set = SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(memory.0)));
            let _ = CloseClipboard();
            if let Err(e) = set {
                let _ = GlobalFree(Some(memory));
                return Err(fail(e));
            }
        }
        Ok(())
    }

    /// Explorer's own folder picker. Ok(None) when cancelled.
    pub fn pick_folder(owner: isize) -> Result<Option<String>, String> {
        pick_folder_titled(owner, "Add a screenshots folder")
    }

    pub fn pick_folder_titled(owner: isize, title: &str) -> Result<Option<String>, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
            let options = dialog.GetOptions().map_err(|e| e.message().to_string())?;
            dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).map_err(|e| e.message().to_string())?;
            let _ = dialog.SetTitle(&HSTRING::from(title));
            let parent = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(e) = dialog.Show(parent) {
                // HRESULT_FROM_WIN32(ERROR_CANCELLED): the player closed it. Anything else is a real failure.
                if e.code().0 as u32 == 0x8007_04C7 {
                    return Ok(None);
                }
                return Err(format!("{} ({:#010x})", e.message(), e.code().0 as u32));
            }
            let item = dialog.GetResult().map_err(|e| e.message().to_string())?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message().to_string())?;
            let path = name.to_string().map_err(|e| e.to_string())?;
            CoTaskMemFree(Some(name.0 as *const _));
            Ok(Some(path))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("sour-freename-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_name(&dir, "a.png"), dir.join("a.png"));
        std::fs::write(dir.join("a.png"), b"x").unwrap();
        assert_eq!(free_name(&dir, "a.png"), dir.join("a (2).png"));
        std::fs::write(dir.join("a (2).png"), b"x").unwrap();
        assert_eq!(free_name(&dir, "a.png"), dir.join("a (3).png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn helpers_match_java() {
        // Known values for the hash and the file URI.
        assert_eq!(hash(""), "da39a3ee5e6b4b0d3255");
        assert_eq!(hash("abc"), "a9993e364706816aba3e");
        #[cfg(windows)]
        {
            assert_eq!(file_uri(r"C:\Users\a b\shot #1.png"), "file:///C:/Users/a%20b/shot%20%231.png");
            assert_eq!(file_uri(r"C:\x\é[1].png"), "file:///C:/x/é%5B1%5D.png");
        }
        #[cfg(not(windows))]
        assert_eq!(file_uri("/home/a b/shot #1.png"), "file:///home/a%20b/shot%20%231.png");
        assert!(same_folder("/Users/a/Old shots/", "/Users/a/Old shots") && !same_folder("/Users/a/Old", "/Users/a/Old shots"));
        assert_eq!(compare_ignore_case("abc", "ABD"), Ordering::Less);
        assert_eq!(compare_ignore_case("G", "g"), Ordering::Equal);
        assert_eq!(compare_ignore_case("Modern", "g"), Ordering::Greater);
    }

    /// `SOUR_PARITY_SHOTS={"data":..,"profiles":[..],"mc":..|null,"custom":[..]}` prints the
    /// `screenshots` push as `PARITY {...}`. Reads only.
    #[test]
    fn parity_shots() {
        let Ok(spec) = std::env::var("SOUR_PARITY_SHOTS") else { return };
        let spec: Value = serde_json::from_str(&spec).expect("spec json");
        let strings = |v: &Value| -> Vec<String> {
            v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        let inp = Inputs {
            data_dir: spec["data"].as_str().unwrap_or("").to_string(),
            profile_names: strings(&spec["profiles"]),
            minecraft_dir: spec["mc"].as_str().map(str::to_string),
            custom: strings(&spec["custom"]),
        };
        let (_, shots, mut payload) = catalogue(&inp);
        // Thumbnail NAMES, whether or not they exist yet: that is what both sides must agree on.
        let cache = thumb_cache(&inp.data_dir);
        payload["thumbNames"] = json!(shots.iter().map(|s| thumb_path(&cache, s)).collect::<Vec<_>>());
        println!("PARITY {payload}");
    }
}
