//! "Import from another client" (`profiles.importSources`, `profiles.import`): detection, the file copy,
//! the HUD layout (layout.rs), Sour's performance settings put back after the copy, and the receipt.
//!
//! `profiles.import` first creates the profile (profiles.rs `create_imported_profile`: new profile, made
//! active, saved, base folders) and gets the instance folder back. Everything after - copying the other
//! client's files, putting Sour's performance settings back, the HUD layout staged for the game, the
//! receipt and the `profiles.importDone` push - happens here, on a worker thread.
//!
//! Detection reads the launcher's home (`install::home()`) and the real `%APPDATA%`. Only ever READS the
//! other clients' folders.

use crate::jjson::{self, java_blank, java_eq_ignore_case, java_trim, J};
use crate::layout::{self, Layout};
use crate::state::StateHub;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug)]
pub struct Source {
    pub client: String,
    pub root: Option<PathBuf>,
}

/// What the last detection found: the page can only import from what it was shown.
static DETECTED: Mutex<Vec<Source>> = Mutex::new(Vec::new());

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    match action {
        "profiles.importSources" => {
            let app = app.clone();
            std::thread::spawn(move || {
                let home = crate::install::home();
                let sources = detect(&home, std::env::var("APPDATA").ok().filter(|_| cfg!(windows)).as_deref());
                *DETECTED.lock().unwrap() = sources.clone();
                let taken = taken_names(&app);
                let rows = rows(&sources, &taken, &home);
                app.state::<crate::PushQueue>().push(&app, json!({ "type": "profiles.importSources", "sources": rows }));
            });
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        "profiles.import" => Some(start_import(app, request).await),
        _ => None,
    }
}

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        other => crate::appearance::java_string_of(other, ""),
    }
}

/// A boolean option of the request, `fallback` when absent or not a boolean.
fn flag(request: &Value, key: &str, fallback: bool) -> bool {
    match request.get(key) {
        Some(Value::Bool(b)) => *b,
        None | Some(Value::Null) => fallback,
        other => crate::appearance::java_string_of(other, "").eq_ignore_ascii_case("true"),
    }
}

fn taken_names(app: &AppHandle) -> Vec<String> {
    let profiles = app.state::<StateHub>().get(&["profiles"]).unwrap_or(Value::Null);
    profiles.as_array().into_iter().flatten().filter_map(|p| p.get("name").and_then(Value::as_str).map(String::from)).collect()
}

pub struct Flags {
    pub game: bool,
    pub optifine: bool,
    pub servers: bool,
    pub hud: bool,
}

async fn start_import(app: &AppHandle, request: &Value) -> Result<String, String> {
    let client = java_trim(&text(request.get("source"))).to_string();
    let source = DETECTED.lock().unwrap().iter().find(|s| s.client == client).cloned();
    let Some(source) = source.filter(|s| s.root.is_some()) else {
        let error = if java_blank(&client) {
            "Pick a client to import from.".to_string()
        } else {
            format!("{client} was not detected on this PC.")
        };
        return Ok(json!({ "error": error }).to_string());
    };
    let taken = taken_names(app);
    let mut source_profile = text(request.get("profile")); // untrimmed: a Badlion name can end in a space
    if java_blank(&source_profile) {
        source_profile.clear();
    }
    let label = java_trim(&text(request.get("profileLabel"))).to_string();
    let mut name = java_trim(&text(request.get("name"))).to_string();
    if java_blank(&name) && !java_blank(&source_profile) {
        let shown = if java_blank(&label) { source_profile.clone() } else { label };
        name = unique_name(&format!("{} - {shown}", source.client), &taken);
    }
    if java_blank(&name) {
        name = suggest_name(&source.client, &taken);
    }
    let flags = Flags {
        game: flag(request, "gameSettings", true),
        optifine: flag(request, "optifine", true),
        servers: flag(request, "servers", true),
        hud: flag(request, "hudLayout", true),
    };

    let mut reply = crate::profiles::create_imported_profile(app, &name).await?;
    let map = reply.as_object_mut().ok_or("500: no profile was made")?;
    let instance = map.remove("importInstance").and_then(|v| v.as_str().map(PathBuf::from));
    let profile_name = map.remove("importProfile").and_then(|v| v.as_str().map(String::from)).unwrap_or(name);
    let folders_failed = map.remove("importError").and_then(|v| v.as_str().map(String::from));
    let Some(instance) = instance else {
        return Ok(reply.to_string()); // no profile made (an error reply): pass it on as it is
    };

    let app2 = app.clone();
    std::thread::spawn(move || {
        let mut done = json!({ "type": "profiles.importDone", "profile": profile_name });
        match folders_failed {
            Some(e) => done["error"] = json!(e),
            None => match run_import(&instance, &source, &source_profile, &profile_name, &flags, &crate::install::home()) {
                Ok(result) => {
                    done["copied"] = json!(result.copied);
                    done["skipped"] = json!(result.skipped);
                    write_receipt(&instance, &source, &source_profile, &flags, &result);
                }
                Err(e) => done["error"] = json!(format!("Import failed: {e}")),
            },
        }
        app2.state::<crate::PushQueue>().push(&app2, done);
    });
    Ok(reply.to_string())
}

/// The `profiles.importSources` rows.
pub fn rows(sources: &[Source], taken: &[String], home: &Path) -> Vec<Value> {
    sources
        .iter()
        .map(|s| {
            let profiles: Vec<Value> = match &s.root {
                Some(root) => layout::list_profiles(&s.client, root, home)
                    .into_iter()
                    .map(|p| json!({ "id": p.id, "label": p.label, "active": p.active }))
                    .collect(),
                None => vec![],
            };
            json!({
                "client": s.client,
                "available": s.root.is_some(),
                "root": s.root.as_ref().map(|r| r.display().to_string()).unwrap_or_default(),
                "suggestedName": suggest_name(&s.client, taken),
                "profiles": profiles,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Names

fn lower_set(taken: &[String]) -> Vec<String> {
    taken.iter().map(|t| java_trim(t).to_lowercase()).collect()
}

/// "Imported <client> Profile N", the first N no profile uses.
pub fn suggest_name(client: &str, taken: &[String]) -> String {
    let base = format!("Imported {} Profile ", if java_blank(client) { "Client" } else { java_trim(client) });
    let lower = lower_set(taken);
    for n in 1..10_000 {
        let candidate = format!("{base}{n}");
        if !lower.contains(&candidate.to_lowercase()) {
            return candidate;
        }
    }
    format!("{base}{}", chrono::Utc::now().timestamp_millis())
}

/// base, or "base 2", "base 3"...
pub fn unique_name(base: &str, taken: &[String]) -> String {
    let lower = lower_set(taken);
    let mut candidate = base.to_string();
    let mut n = 2;
    while lower.contains(&candidate.to_lowercase()) && n < 10_000 {
        candidate = format!("{base} {n}");
        n += 1;
    }
    candidate
}

// ---------------------------------------------------------------------------------------------
// Detection

fn has_options(dir: &Path) -> bool {
    dir.join("options.txt").is_file()
}

/// The text as a path, None where Windows would refuse the name.
fn java_path(text: &str) -> Option<PathBuf> {
    let bad = text.chars().enumerate().any(|(i, c)| (c as u32) < 32 || "<>\"|?*".contains(c) || (c == ':' && i != 1));
    (!bad).then(|| PathBuf::from(crate::appearance::java_path(text)))
}

pub fn detect(home: &Path, appdata: Option<&str>) -> Vec<Source> {
    let app_data = appdata.and_then(java_path).unwrap_or_else(|| home.join("AppData").join("Roaming"));
    let mc = shared_minecraft(home, appdata);
    let badlion_installed = app_data.join("Badlion Client").is_dir() || mc.join("badlion_settings.json").is_file();
    let badlion = if badlion_installed && has_options(&mc) {
        Some(mc.clone())
    } else {
        first_options_holder(&[app_data.join("Badlion Client"), home.join(".badlion")])
    };
    let feather = first_options_holder(&[
        home.join(".feather"),
        app_data.join(".feather"),
        app_data.join("Feather"),
        app_data.join("feather-client"),
    ]);
    let lunar = find_lunar_settings_dir(&home.join(".lunarclient"));
    vec![
        Source { client: "Badlion".into(), root: badlion },
        Source { client: "Feather".into(), root: feather },
        Source { client: "Lunar".into(), root: lunar },
        Source { client: "Vanilla".into(), root: has_options(&mc).then_some(mc) },
    ]
}

fn shared_minecraft(home: &Path, appdata: Option<&str>) -> PathBuf {
    appdata.and_then(java_path).unwrap_or_else(|| home.to_path_buf()).join(".minecraft")
}

/// Every regular `options.txt` up to 6 levels down. The walk descends into a junction (and any other
/// directory reparse point) but not into a directory symlink, and stops dead at the first folder it
/// cannot open: Err carries what it had found by then.
fn walk_options(root: &Path) -> Result<Vec<PathBuf>, Vec<PathBuf>> {
    fn visit(dir: &Path, depth: usize, hits: &mut Vec<PathBuf>) -> Result<(), ()> {
        for entry in std::fs::read_dir(dir).map_err(|_| ())? {
            let entry = entry.map_err(|_| ())?;
            let path = entry.path();
            if entry.file_name() == "options.txt" && path.is_file() {
                hits.push(path.clone());
            }
            if depth + 1 < 6 && walks_into(&entry) {
                visit(&path, depth + 1, hits)?;
            }
        }
        Ok(())
    }
    let mut hits = Vec::new();
    match visit(root, 0, &mut hits) {
        Ok(()) => Ok(hits),
        Err(()) => Err(hits),
    }
}

/// A directory without following links: the directory bit, unless it is a SYMLINK.
#[cfg(windows)]
fn walks_into(entry: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const DIRECTORY: u32 = 0x10;
    const REPARSE_POINT: u32 = 0x400;
    const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;
    let Ok(meta) = entry.metadata() else { return false };
    let attrs = meta.file_attributes();
    if attrs & DIRECTORY == 0 {
        return false;
    }
    attrs & REPARSE_POINT == 0 || reparse_tag(&entry.path()) != Some(IO_REPARSE_TAG_SYMLINK)
}

#[cfg(windows)]
fn reparse_tag(path: &Path) -> Option<u32> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW};
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(&HSTRING::from(path.as_os_str()), &mut data) }.ok()?;
    let _ = unsafe { FindClose(handle) };
    Some(data.dwReserved0)
}

#[cfg(not(windows))]
fn walks_into(entry: &std::fs::DirEntry) -> bool {
    entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
}

fn first_options_holder(candidates: &[PathBuf]) -> Option<PathBuf> {
    if let Some(c) = candidates.iter().find(|c| has_options(c)) {
        return Some(c.clone());
    }
    let mut hits = Vec::new();
    for c in candidates.iter().filter(|c| c.is_dir()) {
        hits.extend(walk_options(c).unwrap_or_else(|partial| partial)); // a failed walk keeps its hits
    }
    let best = max_first(hits, |p| (p.to_string_lossy().contains("1.8") as i32, layout::mtime(p)))?;
    best.parent().map(Path::to_path_buf)
}

fn find_lunar_settings_dir(lunar: &Path) -> Option<PathBuf> {
    if !lunar.is_dir() {
        return None;
    }
    if let Some(configured) = lunar_game_directory(lunar).filter(|c| has_options(c)) {
        return Some(configured);
    }
    let hits = walk_options(lunar).ok()?;
    let name_count = |p: &PathBuf| p.components().filter(|c| matches!(c, std::path::Component::Normal(_))).count() as i64;
    let best = max_first(hits, |p| (p.to_string_lossy().contains("1.8") as i32, -name_count(p), layout::mtime(p)))?;
    best.parent().map(Path::to_path_buf)
}

fn lunar_game_directory(lunar: &Path) -> Option<PathBuf> {
    let config = lunar.join("settings").join("launcher.json");
    if !config.is_file() {
        return None;
    }
    let top = jjson::parse(&layout::read_text(&config).ok()?).ok()?;
    let dir = top.get("settings").filter(|s| s.is_map())?.get("gameDirectory").and_then(J::str)?;
    if java_blank(dir) {
        return None;
    }
    java_path(dir).filter(|p| p.is_dir())
}

fn max_first<T, K: PartialOrd>(items: Vec<T>, key: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(T, K)> = None;
    for item in items {
        let k = key(&item);
        if best.as_ref().is_none_or(|(_, bk)| k > *bk) {
            best = Some((item, k));
        }
    }
    best.map(|(t, _)| t)
}

// ---------------------------------------------------------------------------------------------
// The copy

#[derive(Default, Debug)]
pub struct ImportResult {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
}

/// Everything after the profile and its folders exist.
pub fn run_import(instance: &Path, source: &Source, source_profile: &str, profile_name: &str, flags: &Flags, home: &Path) -> Result<ImportResult, String> {
    let mut result = import_into(instance, source, flags)?;
    if flags.hud {
        let root = source.root.clone().unwrap_or_default();
        let layout = if source.root.is_some() {
            layout::read_layout(&source.client, &root, source_profile, home)
        } else {
            Layout::new() // no root: an empty layout
        };
        result.skipped.extend(layout.skipped.iter().cloned());
        let options = instance.join("options.txt");
        if layout.gui_scale >= 0 && options.is_file() {
            match set_keys(&options, &[("guiScale".into(), layout.gui_scale.to_string())]) {
                Ok(_) => result.copied.push("GUI scale".into()),
                Err(e) => result.skipped.push(format!("GUI scale — {e}")),
            }
        }
        match write_migration(instance, &layout, &source.client, profile_name) {
            Ok(written) => {
                if !written.is_empty() || !layout.settings.is_empty() {
                    let from_profile = if java_blank(&layout.source_profile) {
                        String::new()
                    } else {
                        format!(" profile \"{}\"", layout.source_profile)
                    };
                    result.copied.push(format!(
                        "HUD layout + mod settings — {} mods and {} of their settings staged from {}{from_profile}, applied when you first launch this profile ({})",
                        written.len(),
                        layout.settings.len(),
                        source.client,
                        written.join(", ")
                    ));
                }
            }
            Err(e) => result.skipped.push(format!("HUD layout — could not write it into the new profile ({e})")),
        }
    }
    Ok(result)
}

/// Copies the other client's files into `instance`.
pub fn import_into(instance: &Path, source: &Source, flags: &Flags) -> Result<ImportResult, String> {
    let mut result = ImportResult::default();
    std::fs::create_dir_all(instance).map_err(|e| e.to_string())?;
    let from = |name: &str| source.root.as_ref().map(|r| r.join(name));
    if flags.game {
        copy_file(from("options.txt"), &instance.join("options.txt"), "Game settings (options.txt)", &mut result);
    }
    if flags.optifine {
        copy_file(from("optionsof.txt"), &instance.join("optionsof.txt"), "OptiFine settings (optionsof.txt)", &mut result);
    }
    if flags.servers {
        copy_file(from("servers.dat"), &instance.join("servers.dat"), "Server list (servers.dat)", &mut result);
    }
    let flipped = enforce_after_import(instance, flags.game, flags.optifine);
    if !flipped.is_empty() {
        result.copied.push(format!("Performance settings Sour keeps on, switched back on: {}", flipped.join(", ")));
    }
    Ok(result)
}

fn copy_file(from: Option<PathBuf>, to: &Path, label: &str, result: &mut ImportResult) {
    let Some(from) = from.filter(|f| f.is_file()) else {
        result.skipped.push(format!("{label} — not found in source"));
        return;
    };
    let copied = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(&from, to));
    match copied {
        Ok(_) => result.copied.push(label.into()),
        Err(e) => result.skipped.push(format!("{label} — {e}")),
    }
}

// ---------------------------------------------------------------------------------------------
// OptiFine defaults: the performance traps an import brings back in

/// {key, value Sour wants, value when absent, label}
const VANILLA_PERF: &[[&str; 4]] = &[["useVbo", "true", "false", "VBOs"], ["fboEnable", "true", "true", "Framebuffers (FBO)"]];
const OPTIFINE_PERF: &[[&str; 4]] = &[
    ["ofRenderRegions", "true", "false", "Render Regions"],
    ["ofSmoothFps", "false", "false", "Smooth FPS off"],
    ["ofFastMath", "true", "false", "Fast Math"],
];

pub fn enforce_after_import(instance: &Path, vanilla: bool, optifine: bool) -> Vec<String> {
    let mut flipped = Vec::new();
    // One try: a failure on options.txt leaves optionsof.txt alone too.
    if vanilla {
        match enforce(&instance.join("options.txt"), VANILLA_PERF) {
            Ok(f) => flipped.extend(f),
            Err(_) => return flipped,
        }
    }
    if optifine {
        if let Ok(f) = enforce(&instance.join("optionsof.txt"), OPTIFINE_PERF) {
            flipped.extend(f);
        }
    }
    flipped
}

/// Strict UTF-8: malformed bytes are an error.
fn read_utf8(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "Input length = 1".to_string())
}

/// Split on `\r?\n`, keeping trailing empty pieces.
fn split_lines(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split('\n').collect();
    let last = parts.len() - 1;
    for p in parts.iter_mut().take(last) {
        *p = p.strip_suffix('\r').unwrap_or(p);
    }
    parts
}

fn enforce(file: &Path, rows: &[[&str; 4]]) -> Result<Vec<String>, String> {
    if !file.is_file() {
        return Ok(vec![]);
    }
    let text = read_utf8(file)?;
    let mut current: Vec<(&str, &str)> = Vec::new();
    for line in split_lines(&text) {
        if let Some(colon) = line.find(':').filter(|&c| c > 0) {
            let (k, v) = (&line[..colon], java_trim(&line[colon + 1..]));
            match current.iter_mut().find(|(key, _)| *key == k) {
                Some(slot) => slot.1 = v,
                None => current.push((k, v)),
            }
        }
    }
    let mut wanted = Vec::new();
    let mut flipped = Vec::new();
    for [key, want, default, label] in rows {
        let have = current.iter().find(|(k, _)| k == key).map(|(_, v)| *v).unwrap_or(default);
        if !java_eq_ignore_case(want, have) {
            wanted.push((key.to_string(), want.to_string()));
            flipped.push(label.to_string());
        }
    }
    if !wanted.is_empty() {
        set_keys(file, &wanted)?;
    }
    Ok(flipped)
}

/// Sets `wanted` keys with a text edit that keeps every other line's bytes and endings.
pub fn set_keys(file: &Path, wanted: &[(String, String)]) -> Result<bool, String> {
    if !file.is_file() {
        let out: String = wanted.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
        std::fs::write(file, out).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    let text = read_utf8(file)?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = split_lines(&text);
    let mut out = String::with_capacity(text.len() + 64);
    let mut found: Vec<&str> = Vec::new();
    let mut changed = false;
    for (i, line) in lines.iter().enumerate() {
        let mut line = line.to_string();
        if let Some(colon) = line.find(':').filter(|&c| c > 0) {
            let key = line[..colon].to_string();
            if let Some((k, v)) = wanted.iter().find(|(k, _)| *k == key) {
                found.push(k);
                let replacement = format!("{k}:{v}");
                if line != replacement {
                    line = replacement;
                    changed = true;
                }
            }
        }
        out.push_str(&line);
        if i < lines.len() - 1 {
            out.push_str(newline);
        }
    }
    let mut needs_break = !out.is_empty() && !text.ends_with('\n');
    for (k, v) in wanted {
        if found.contains(&k.as_str()) {
            continue;
        }
        if needs_break {
            out.push_str(newline);
            needs_break = false;
        }
        out.push_str(&format!("{k}:{v}{newline}"));
        changed = true;
    }
    if changed {
        std::fs::write(file, out).map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

// ---------------------------------------------------------------------------------------------
// The staged layout

pub const MIGRATION_FILE: &str = "sourclient-migration.properties";

pub fn write_migration(instance: &Path, layout: &Layout, client: &str, profile_name: &str) -> Result<Vec<String>, String> {
    let mut written = Vec::new();
    if layout.is_empty() {
        return Ok(written);
    }
    let mut props = layout::OMap::default();
    props.put("migration.version", "1".into());
    props.put("migration.source", client.into());
    props.put("migration.profile", layout.source_profile.clone());
    if !java_blank(profile_name) {
        props.put("migration.name", java_trim(profile_name).into());
    }
    for (k, v) in &layout.settings.0 {
        props.put(&format!("setting.{k}"), v.clone());
    }
    for e in &layout.elements {
        if let Some(on) = e.enabled {
            props.put(&format!("module.{}", e.id), on.to_string());
        }
        if e.has_placement() {
            let hud = format!("hud.{}.", e.id);
            props.put(&format!("{hud}anchor"), e.anchor.clone().unwrap_or_default());
            match (e.fx, e.px) {
                (Some(fx), _) => props.put(&format!("{hud}fx"), crate::appearance::java_double(fx)),
                (None, px) => props.put(&format!("{hud}x"), px.map_or("null".into(), |v| v.to_string())),
            }
            match (e.fy, e.py) {
                (Some(fy), _) => props.put(&format!("{hud}fy"), crate::appearance::java_double(fy)),
                (None, py) => props.put(&format!("{hud}y"), py.map_or("null".into(), |v| v.to_string())),
            }
        }
        let state = match e.enabled {
            Some(true) => " (on)",
            Some(false) => " (off)",
            None => "",
        };
        let at = if e.has_placement() { format!(" @ {}", e.anchor.as_deref().unwrap_or("")) } else { String::new() };
        written.push(format!("{}{state}{at}", e.id));
    }
    let file = instance.join("config").join(MIGRATION_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    let comment = format!("SourClient — pending import from {client}; applied and retired by the game on its next launch");
    std::fs::write(&file, properties_store(&props, &comment)).map_err(|e| e.to_string())?;
    Ok(written)
}

/// The Java `.properties` format the game reads: ISO-8859-1, `\uXXXX` past 0x7E, CRLF line ends.
pub(crate) fn properties_store(props: &layout::OMap, comment: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.push(b'#');
    for u in comment.encode_utf16() {
        if u > 0xFF {
            out.extend_from_slice(format!("\\u{u:04X}").as_bytes());
        } else {
            out.push(u as u8);
        }
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(format!("#{}\r\n", chrono::Local::now().format("%a %b %d %H:%M:%S %:z %Y")).as_bytes());
    // Entries sorted by key (as JDK 18+ `Properties.store` writes them, JDK-8231640), in UTF-16 code-unit order.
    let mut rows: Vec<&(String, String)> = props.0.iter().collect();
    rows.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    for (k, v) in rows {
        out.extend_from_slice(save_convert(k, true).as_bytes());
        out.push(b'=');
        out.extend_from_slice(save_convert(v, false).as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// Escapes a key or value for the `.properties` format (`\uXXXX` for non-ASCII; `escape_space` for keys).
pub(crate) fn save_convert(s: &str, escape_space: bool) -> String {
    let mut out = String::new();
    for (x, u) in s.encode_utf16().enumerate() {
        if u > 61 && u < 127 {
            if u == b'\\' as u16 {
                out.push_str("\\\\");
            } else {
                out.push(u as u8 as char);
            }
            continue;
        }
        match u {
            0x20 => out.push_str(if x == 0 || escape_space { "\\ " } else { " " }),
            0x09 => out.push_str("\\t"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x0C => out.push_str("\\f"),
            0x3D | 0x3A | 0x23 | 0x21 => {
                out.push('\\');
                out.push(u as u8 as char);
            }
            _ if !(0x20..=0x7E).contains(&u) => out.push_str(&format!("\\u{u:04X}")),
            _ => out.push(u as u8 as char),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The receipt - never fails the import

pub fn write_receipt(instance: &Path, source: &Source, source_profile: &str, flags: &Flags, result: &ImportResult) {
    let now = chrono::Local::now().naive_local();
    // ISO local time without nanos: the seconds go too when they are zero.
    let when = if now.format("%S").to_string() == "00" {
        now.format("%Y-%m-%dT%H:%M").to_string()
    } else {
        now.format("%Y-%m-%dT%H:%M:%S").to_string()
    };
    let root = source.root.as_ref().map(|r| r.display().to_string()).unwrap_or_else(|| "null".into());
    let mut text = String::from("SourClient import receipt\n");
    text += &format!("when: {when}\n");
    text += &format!("source: {}  {root}\n", source.client);
    text += &format!("source profile: {}\n", if java_blank(source_profile) { "(active)" } else { source_profile });
    text += &format!(
        "asked: gameSettings={} optifine={} servers={} hudLayout={}\n",
        flags.game, flags.optifine, flags.servers, flags.hud
    );
    let size = |p: &Path| match std::fs::metadata(p) {
        Ok(m) if m.is_file() => format!("{} bytes", m.len()),
        _ => "MISSING".into(),
    };
    for name in ["options.txt", "optionsof.txt", "servers.dat"] {
        let from = source.root.as_ref().map(|r| size(&r.join(name))).unwrap_or_else(|| "MISSING".into());
        text += &format!("{name}: source {from}, instance {}\n", size(&instance.join(name)));
    }
    for line in &result.copied {
        text += &format!("copied: {line}\n");
    }
    for line in &result.skipped {
        text += &format!("skipped: {line}\n");
    }
    let receipt = instance.join("sourclient").join("import-receipt.txt");
    let _ = std::fs::create_dir_all(receipt.parent().unwrap()).and_then(|_| std::fs::write(&receipt, text));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_text_edits() {
        let taken = vec!["Imported Lunar Profile 1".to_string(), " lunar - pvp ".to_string()];
        assert_eq!(suggest_name("Lunar", &taken), "Imported Lunar Profile 2");
        assert_eq!(unique_name("Lunar - PvP", &taken), "Lunar - PvP 2");
        assert_eq!(split_lines("a\r\nb\r"), vec!["a", "b\r"]);
        assert_eq!(save_convert(" a=b:c é", true), "\\ a\\=b\\:c\\ \\u00E9");
        assert_eq!(save_convert(" a b", false), "\\ a b");

        let dir = std::env::temp_dir().join(format!("sc-import-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("options.txt");
        std::fs::write(&f, "useVbo:false\r\nfov:0.5").unwrap();
        assert_eq!(enforce(&f, VANILLA_PERF).unwrap(), vec!["VBOs".to_string()]);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "useVbo:true\r\nfov:0.5");
        set_keys(&f, &[("guiScale".into(), "2".into())]).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "useVbo:true\r\nfov:0.5\r\nguiScale:2\r\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs only with SOUR_PARITY_IMPORT = {"spec", "instances", "home", "out"} set; writes
    /// {"sources", "imports"} as JSON.
    #[test]
    fn parity_import() {
        let Ok(raw) = std::env::var("SOUR_PARITY_IMPORT") else { return };
        let cfg: Value = serde_json::from_str(&raw).unwrap();
        let s = |k: &str| cfg[k].as_str().unwrap().to_string();
        let spec: Value = serde_json::from_str(&std::fs::read_to_string(s("spec")).unwrap()).unwrap();
        let home = PathBuf::from(s("home"));
        let taken: Vec<String> = spec["taken"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
        let sources = detect(&home, std::env::var("APPDATA").ok().filter(|_| cfg!(windows)).as_deref());
        let rows = rows(&sources, &taken, &home);
        let mut imports = Vec::new();
        for (i, c) in spec["cases"].as_array().into_iter().flatten().enumerate() {
            let root = c["root"].as_str().unwrap_or("");
            let source = Source {
                client: c["client"].as_str().unwrap_or("null").into(),
                root: (!root.is_empty()).then(|| PathBuf::from(crate::appearance::java_path(root))),
            };
            let profile = c["profile"].as_str().unwrap_or("");
            let on = |k: &str| c[k] != Value::Bool(false);
            let flags = Flags { game: on("gameSettings"), optifine: on("optifine"), servers: on("servers"), hud: on("hudLayout") };
            let instance = PathBuf::from(s("instances")).join(i.to_string());
            match run_import(&instance, &source, profile, c["name"].as_str().unwrap_or("null"), &flags, &home) {
                Ok(r) => {
                    write_receipt(&instance, &source, profile, &flags, &r);
                    imports.push(json!({ "copied": r.copied, "skipped": r.skipped }));
                }
                Err(e) => imports.push(json!({ "error": format!("Import failed: {e}") })),
            }
        }
        std::fs::write(s("out"), json!({ "sources": rows, "imports": imports }).to_string()).unwrap();
        println!("PARITY ok");
    }
}
