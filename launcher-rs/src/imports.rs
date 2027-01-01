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
use crate::importconv::{self, Era};
use crate::layout::{self, Layout};
use crate::state::StateHub;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug)]
pub struct Source {
    pub client: String,
    /// The game folder the import reads: `options.txt`, `servers.dat`, `resourcepacks/`, `saves/`.
    pub root: Option<PathBuf>,
    /// The client's own data folder where that is not the game folder (Dawn's `.dawn`, which holds one game
    /// folder per profile). None for the others.
    pub base: Option<PathBuf>,
}

impl Source {
    pub fn new(client: &str, root: Option<PathBuf>) -> Source {
        Source { client: client.into(), root, base: None }
    }

    /// Dawn and Feather move `options.txt` to `feather/mc_options_v<N>.txt`.
    pub fn feather_layer(&self) -> bool {
        let c = self.client.to_lowercase();
        c.contains("dawn") || c.contains("feather")
    }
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
                let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
                let mut rows = rows(&sources, &taken, &home);
                let targets = crate::profiles::import_targets(&state);
                for r in rows.iter_mut() {
                    let one = r["client"] == "OneClient";
                    if let Some(p) = r["profiles"].as_array_mut() {
                        // a version this account has
                        p.retain(|p| {
                            let id = p["id"].as_str().unwrap_or_default();
                            id.strip_prefix(VERSION_ROW).or(one.then_some(id)).is_none_or(|v| targets.iter().any(|t| t == v))
                        });
                    }
                    r["versions"] = json!(targets);
                }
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
    /// The pack files and which of them are applied, in order.
    pub packs: bool,
    /// Singleplayer worlds.
    pub worlds: bool,
    /// The mods someone added to that client themselves.
    pub mods: bool,
}

impl Flags {
    pub fn all() -> Flags {
        Flags { game: true, optifine: true, servers: true, hud: true, packs: true, worlds: true, mods: true }
    }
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
    let home = crate::install::home();
    let mods_of = source_profile.strip_prefix(VERSION_ROW).map(String::from);
    let label = java_trim(&text(request.get("profileLabel"))).to_string();
    let mut name = java_trim(&text(request.get("name"))).to_string();
    if java_blank(&name) && !java_blank(&source_profile) {
        let shown = if java_blank(&label) { source_profile.clone() } else { label };
        name = unique_name(&format!("{} - {shown}", source.client), &taken);
    }
    if java_blank(&name) {
        name = suggest_name(&source.client, &taken);
    }
    if mods_of.is_some() {
        source_profile.clear(); // a game version, not one of the client's own profiles
    }
    let flags = Flags {
        game: flag(request, "gameSettings", true),
        optifine: flag(request, "optifine", true),
        servers: flag(request, "servers", true),
        hud: flag(request, "hudLayout", true),
        packs: flag(request, "resourcePacks", true),
        worlds: flag(request, "worlds", true),
        mods: flag(request, "extraMods", true),
    };
    // A Dawn profile is its own game folder: read that one, and default to the version it runs.
    let mut source = source;
    let mut wanted = java_trim(&text(request.get("version"))).to_string();
    if let Some(v) = mods_of.as_ref().filter(|_| wanted.is_empty()) {
        wanted = v.clone();
    }
    let mut mods: Vec<ModDir> = if flags.mods { mod_dirs(&source, &home) } else { vec![] };
    if let Some(base) = source.base.clone() {
        let profiles = dawn_profiles(&base);
        let picked = profiles.iter().find(|p| p.id == source_profile).or_else(|| dawn_default(&profiles));
        if let Some(p) = picked {
            source.root = Some(p.game_dir.clone());
            mods.retain(|m| m.profile == p.id);
            if wanted.is_empty() {
                wanted = p.version.clone();
            }
        }
    }
    // OneClient's profiles are its game versions.
    let oneclient = source.client == "OneClient";
    if oneclient && wanted.is_empty() {
        wanted = source_profile.clone();
    }
    if source.base.is_none() {
        let from = if !oneclient { mods_of.unwrap_or_default() } else if source_profile.is_empty() { "1.8.9".into() } else { source_profile.clone() };
        mods.retain(|m| !from.is_empty() && (m.version == from || m.version.is_empty()));
    }
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let (version, loader, refused) = crate::profiles::import_target(&state, &wanted);
    let target_note = refused.then(|| format!("Made on {version}: {wanted} is not one this account can play yet"));

    let mut reply = crate::profiles::create_imported_profile(app, &name, Some((&version, loader))).await?;
    let map = reply.as_object_mut().ok_or("500: no profile was made")?;
    let instance = map.remove("importInstance").and_then(|v| v.as_str().map(PathBuf::from));
    let profile_name = map.remove("importProfile").and_then(|v| v.as_str().map(String::from)).unwrap_or(name);
    let folders_failed = map.remove("importError").and_then(|v| v.as_str().map(String::from));
    let Some(instance) = instance else {
        return Ok(reply.to_string()); // no profile made (an error reply): pass it on as it is
    };

    // The new profile is the active one.
    let profile_id = app.state::<StateHub>().get(&["activeProfileId"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let app2 = app.clone();
    std::thread::spawn(move || {
        let mut done = json!({ "type": "profiles.importDone", "profile": profile_name });
        match folders_failed {
            Some(e) => done["error"] = json!(e),
            None => match run_import(&instance, &source, &source_profile, &profile_name, &flags, &home, &version) {
                Ok(mut result) => {
                    if let Some(note) = target_note {
                        result.skipped.insert(0, note);
                    }
                    if !mods.is_empty() {
                        match crate::modlocal::import_extra(&app2, &profile_id, &source.client, &mods) {
                            Ok(crate::modlocal::Extras { added, left, had }) => {
                                done["mods"] = json!(added.len());
                                done["modsLeft"] = json!(left.iter().map(|l| l.split(": ").next().unwrap_or(l)).collect::<Vec<_>>());
                                result.copied.extend(added.iter().map(|m| format!("Mod: {m}")));
                                result.skipped.extend(left.iter().map(|m| format!("Mod: {m}")));
                                result.skipped.extend(had.iter().map(|m| format!("Mod: {m}: Sour Client has it already.")));
                            }
                            Err(e) => {
                                done["modsError"] = json!(true);
                                result.skipped.push(format!("Extra mods: {e}"));
                            }
                        }
                    }
                    done["copied"] = json!(result.copied);
                    done["skipped"] = json!(result.skipped);
                    write_receipt(&instance, &source, &source_profile, &flags, &result, &version);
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
            let mut version = String::new();
            let mods = mod_dirs(s, home);
            let has = |ok: &dyn Fn(&ModDir) -> bool| mods.iter().any(ok);
            let profiles: Vec<Value> = match (&s.base, &s.root) {
                // Dawn: each of its profiles is a game folder on its own version
                (Some(base), _) => {
                    let all = dawn_profiles(base);
                    let default = dawn_default(&all).map(|p| p.id.clone());
                    if let Some(d) = all.iter().find(|p| Some(&p.id) == default.as_ref()) {
                        version = d.version.clone();
                    }
                    let mut rows: Vec<Value> = all
                        .iter()
                        .map(|p| json!({ "id": p.id, "label": format!("{} ({})", p.name, p.version), "active": Some(&p.id) == default.as_ref(), "version": p.version, "mods": has(&|m| m.profile == p.id) }))
                        .collect();
                    rows.sort_by_key(|r| if r["active"] == json!(true) { 0 } else { 1 });
                    rows
                }
                (None, Some(root)) if s.client == "OneClient" => {
                    let all = oneclient_versions(root);
                    if let Some(v) = all.first() {
                        version = v.clone();
                    }
                    all.iter().enumerate().map(|(i, v)| json!({ "id": v, "label": v, "active": i == 0, "mods": has(&|m| m.version == *v) })).collect()
                }
                (None, Some(root)) => layout::list_profiles(&s.client, root, home)
                    .into_iter()
                    .map(|p| json!({ "id": p.id, "label": p.label, "active": p.active }))
                    // the client's own profiles are made on 1.8.9; a version with added mods is a choice of its own
                    .chain(mod_versions(&mods).into_iter().map(|v| json!({ "id": format!("{VERSION_ROW}{v}"), "label": v, "active": false, "mods": true })))
                    .collect(),
                _ => vec![],
            };
            json!({
                "client": s.client,
                "available": s.root.is_some(),
                "root": s.root.as_ref().map(|r| r.display().to_string()).unwrap_or_default(),
                "suggestedName": suggest_name(&s.client, taken),
                "profiles": profiles,
                "version": if version.is_empty() { "1.8.9".to_string() } else { version },
            })
        })
        .collect()
}

/// Marks a row of the import list that is a game version with added mods, not one of the client's own profiles.
const VERSION_ROW: &str = "v:";

/// A folder with mods the player added to another client. `version` and `loader` are empty where the folder doesn't say.
#[derive(Clone, Debug)]
pub struct ModDir {
    pub dir: PathBuf,
    pub version: String,
    pub loader: String,
    /// The Dawn profile it belongs to.
    pub profile: String,
}

/// Where `source` keeps mods the player added, only folders with a jar in them. Badlion has none: it runs no mod loader.
/// shortcut: Lunar's modpack and custom profiles (`profiles/<name>/mods`) are left out, their game version is only in its database.
pub fn mod_dirs(source: &Source, home: &Path) -> Vec<ModDir> {
    let dirs = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out: Vec<ModDir> = vec![];
    let mut add = |dir: PathBuf, version: &str, loader: &str, profile: &str| out.push(ModDir { dir, version: version.into(), loader: loader.to_lowercase(), profile: profile.into() });
    let Some(root) = source.root.as_deref() else { return out };
    match source.client.as_str() {
        "OneClient" => {
            for c in dirs(root.with_file_name("clusters")) {
                if let Some((v, loader)) = name(&c).split_once(' ') {
                    add(c.join("mods"), v, loader, "");
                }
            }
        }
        "Dawn" => {
            for p in source.base.as_deref().map(dawn_profiles).unwrap_or_default() {
                add(p.mods, &p.version, &p.loader, &p.id);
            }
        }
        "Lunar" => {
            for m in dirs(home.join(".lunarclient").join("profiles")).into_iter().flat_map(|p| dirs(p.join("mods"))) {
                if let Some(v) = name(&m).strip_prefix("fabric-") {
                    add(m.clone(), v, "fabric", "");
                }
            }
        }
        // .feather/user-mods/<version>-<loader>, from a report on GitHub (Skidamek/AutoModpack#154); no install to check it on
        "Feather" => {
            let own = home.join(".feather");
            for m in dirs(if root.join("user-mods").is_dir() { root } else { &own }.join("user-mods")) {
                if let Some((v, loader)) = name(&m).rsplit_once('-') {
                    add(m.clone(), v, loader, "");
                }
            }
        }
        "Vanilla" => {
            add(root.join("mods"), "", "", "");
            for m in dirs(root.join("mods")) {
                if has_layout_reader(&name(&m)) {
                    add(m.clone(), &name(&m), "forge", "");
                }
            }
        }
        _ => {}
    }
    out.retain(|m| !jars(&m.dir).is_empty());
    out
}

fn jars(dir: &Path) -> Vec<PathBuf> {
    let jar = |p: &PathBuf| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar"));
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(jar).collect()
}

/// The versions Sour Client has that these folders hold mods for. A folder that doesn't say is judged by its jars.
fn mod_versions(mods: &[ModDir]) -> Vec<String> {
    let fabric = |p: &PathBuf| std::fs::File::open(p).ok().and_then(|f| zip::ZipArchive::new(f).ok()).is_some_and(|z| z.index_for_name("fabric.mod.json").is_some());
    let mut all: Vec<&str> = vec![];
    for m in mods {
        if !m.version.is_empty() {
            all.push(&m.version);
            continue;
        }
        let (new, old): (Vec<_>, Vec<_>) = jars(&m.dir).into_iter().partition(fabric);
        all.extend(if old.is_empty() { &[][..] } else { &["1.8.9"] });
        all.extend(if new.is_empty() { &[][..] } else { &["1.21.11", "26.3"] });
    }
    ["1.8.9", "1.21.11", "26.3"].into_iter().filter(|v| all.contains(v)).map(String::from).collect()
}

/// OneClient's game versions that Sour Client has too, the one started last first. `root` is its `.minecraft`; each
/// version keeps its mods and logs in `clusters/<version> <loader>` beside it.
fn oneclient_versions(root: &Path) -> Vec<String> {
    let used = |p: &Path| std::fs::metadata(p.join("logs").join("latest.log")).and_then(|m| m.modified()).ok();
    let mut all: Vec<_> = std::fs::read_dir(root.with_file_name("clusters"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().to_string_lossy().split_once(' ')?.0.to_string(), used(&e.path()))))
        .filter(|(v, _)| has_layout_reader(v))
        .collect();
    let order = |v: &str| ["1.8.9", "1.21.11", "26.3"].iter().position(|x| *x == v);
    all.sort_by(|a, b| b.1.cmp(&a.1).then(order(&a.0).cmp(&order(&b.0))));
    all.into_iter().map(|(v, _)| v).collect()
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

/// Where this OS keeps what the clients name. Windows: `%APPDATA%` and `%APPDATA%\.minecraft`. macOS:
/// `~/Library/Application Support` and its `minecraft` (no dot - the vanilla launcher's folder, which Lunar and
/// Badlion play from by default). Linux: `~/.config` and the home folder, and `~/.minecraft`.
pub struct Roots {
    pub home: PathBuf,
    /// The per-user application data folders, most likely first.
    pub app_data: Vec<PathBuf>,
    /// The vanilla launcher's game folder.
    pub minecraft: PathBuf,
}

pub fn roots(home: &Path, appdata: Option<&str>) -> Roots {
    if cfg!(windows) {
        let app_data = appdata.and_then(java_path).unwrap_or_else(|| home.join("AppData").join("Roaming"));
        let minecraft = appdata.and_then(java_path).unwrap_or_else(|| home.to_path_buf()).join(".minecraft");
        Roots { home: home.into(), app_data: vec![app_data], minecraft }
    } else if cfg!(target_os = "macos") {
        let support = home.join("Library").join("Application Support");
        Roots { home: home.into(), minecraft: support.join("minecraft"), app_data: vec![support] }
    } else {
        Roots { home: home.into(), app_data: vec![home.join(".config"), home.join(".local").join("share")], minecraft: home.join(".minecraft") }
    }
}

pub fn detect(home: &Path, appdata: Option<&str>) -> Vec<Source> {
    detect_in(&roots(home, appdata))
}

pub fn detect_in(r: &Roots) -> Vec<Source> {
    let home = r.home.as_path();
    let mc = r.minecraft.clone();
    let in_app_data = |names: &[&str]| -> Vec<PathBuf> { r.app_data.iter().flat_map(|a| names.iter().map(move |n| a.join(n))).collect() };
    let badlion_installed = in_app_data(&["Badlion Client"]).iter().any(|d| d.is_dir()) || mc.join("badlion_settings.json").is_file();
    let badlion = if badlion_installed && has_options(&mc) {
        Some(mc.clone())
    } else {
        let mut c = in_app_data(&["Badlion Client"]);
        c.push(home.join(".badlion"));
        first_options_holder(&c)
    };
    let mut feather_dirs = vec![home.join(".feather")];
    feather_dirs.extend(in_app_data(&[".feather", "Feather", "feather-client", "feather"]));
    // Feather can play from .minecraft: then only its own folder of added mods says it is here.
    let feather = first_options_holder(&feather_dirs).or_else(|| (home.join(".feather").join("user-mods").is_dir() && options_file(&mc, true).is_some()).then(|| mc.clone()));
    let mut dawn_dirs = in_app_data(&[".dawn", "Dawn", "dawn"]);
    dawn_dirs.push(home.join(".dawn"));
    let dawn_base = dawn_dirs.into_iter().find(|d| !dawn_profiles(d).is_empty());
    let dawn_root = dawn_base.as_ref().and_then(|b| dawn_default(&dawn_profiles(b)).map(|p| p.game_dir.clone()));
    let lunar = find_lunar_settings_dir(&home.join(".lunarclient"));
    // OneClient keeps one game folder for all its versions beside its own database
    let oneclient = in_app_data(&["Polyfrost/OneClient", "OneClient"]).into_iter().map(|d| d.join(".minecraft")).find(|d| has_options(d));
    vec![
        Source::new("Badlion", badlion),
        Source { client: "Dawn".into(), root: dawn_root, base: dawn_base },
        Source::new("Feather", feather),
        Source::new("Lunar", lunar),
        Source::new("OneClient", oneclient),
        Source::new("Vanilla", has_options(&mc).then_some(mc)),
    ]
}

// ---------------------------------------------------------------------------------------------
// Dawn (Feather's successor): `<.dawn>/profiles/<id>/profile.json` names each profile's version, and a profile in
// an Auto Sync group plays from `<.dawn>/auto-sync/groups/<group>` (worlds, servers, packs shared by the group),
// one that is not from its own `private-game-content`. Its game settings are `feather/mc_options_v1.txt` in that
// folder - the Feather layer moves `options.txt` there - and the `options.txt` beside a profile is a stub.

#[derive(Clone, Debug, PartialEq)]
pub struct DawnProfile {
    pub id: String,
    pub name: String,
    pub version: String,
    pub game_dir: PathBuf,
    pub loader: String,
    /// Its own mods folder, also when its settings are shared with a group.
    pub mods: PathBuf,
}

pub fn dawn_profiles(base: &Path) -> Vec<DawnProfile> {
    let Ok(entries) = std::fs::read_dir(base.join("profiles")) else { return vec![] };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let file = e.path().join("profile.json");
        let Some(top) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let p = &top["profile"];
        let id = p["id"].as_str().map(String::from).unwrap_or_else(|| e.file_name().to_string_lossy().into_owned());
        let member = &p["settings"]["autoSyncMembership"];
        let game_dir = match (member["kind"].as_str(), member["groupId"].as_str()) {
            (Some("Member"), Some(group)) if !group.is_empty() => base.join("auto-sync").join("groups").join(group),
            _ => e.path().join("private-game-content"),
        };
        out.push(DawnProfile {
            name: p["name"].as_str().unwrap_or(&id).to_string(),
            version: p["minecraftVersion"].as_str().unwrap_or("1.8.9").to_string(),
            loader: p["loader"]["kind"].as_str().unwrap_or_default().to_string(),
            mods: e.path().join("private-game-content").join("mods"),
            id,
            game_dir,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// The profile an import reads when none is picked: a 1.8 one (what a PvP player came for), then the one whose
/// settings were written last.
pub fn dawn_default(profiles: &[DawnProfile]) -> Option<&DawnProfile> {
    let key = |p: &DawnProfile| (p.version.starts_with("1.8") as i32, options_file(&p.game_dir, true).map(|f| layout::mtime(&f)).unwrap_or_default());
    let mut best: Option<&DawnProfile> = None;
    for p in profiles {
        if best.is_none_or(|b| key(p) > key(b)) {
            best = Some(p);
        }
    }
    best
}

/// The game settings file a game folder holds: for Dawn/Feather (`feather_layer`) their redirected
/// `feather/mc_options_v<N>.txt` (highest N) when there is one, else `options.txt`. Only for those two: a
/// `.minecraft` Feather once played from keeps its own `feather/` files beside the `options.txt` Lunar and Badlion
/// write, and reading those for Badlion imported the wrong settings.
pub fn options_file(root: &Path, feather_layer: bool) -> Option<PathBuf> {
    let feather = root.join("feather");
    if !feather_layer {
        return has_options(root).then(|| root.join("options.txt"));
    }
    let mut best: Option<(u32, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(&feather) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(n) = name.strip_prefix("mc_options_v").and_then(|r| r.strip_suffix(".txt")).and_then(|n| n.parse::<u32>().ok()) else { continue };
            if e.path().is_file() && best.as_ref().is_none_or(|(b, _)| n > *b) {
                best = Some((n, e.path()));
            }
        }
    }
    best.map(|(_, p)| p).or_else(|| has_options(root).then(|| root.join("options.txt")))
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

/// The versions whose Sour mod applies `config/sourclient-migration.properties` on its first start.
pub fn has_layout_reader(version: &str) -> bool {
    matches!(version.trim(), "1.8.9" | "1.21.11" | "26.3")
}

/// Everything after the profile and its folders exist.
pub fn run_import(
    instance: &Path,
    source: &Source,
    source_profile: &str,
    profile_name: &str,
    flags: &Flags,
    home: &Path,
    version: &str,
) -> Result<ImportResult, String> {
    let mut result = import_into(instance, source, flags, version)?;
    // The staged layout is read by SourClientMigration, which 1.8.9, 1.21.11 and 26.3 all have.
    // Any other version gets the GUI scale alone.
    let staged = has_layout_reader(version);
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
        if !staged && !layout.is_empty() {
            result.skipped.push(format!("HUD layout — {version} does not take HUD layouts from other clients yet"));
        }
        if !staged {
            return Ok(result);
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

/// Copies the other client's files into `instance`:
/// - `options.txt` is CONVERTED to the profile's version (`importconv`): key codes ↔ key names, the pack list's
///   `file/` prefix and "use anyway" marks, the language code's case.
/// - `optionsof.txt` is OptiFine's, and only the 1.8.9 profile runs OptiFine.
/// - The pack files and worlds go into the instance's `resourcepacks/` and `saves/`, which are links to the shared
///   `.minecraft` ones: a client that already plays from that folder (Lunar, Badlion by default) copies nothing.
pub fn import_into(instance: &Path, source: &Source, flags: &Flags, version: &str) -> Result<ImportResult, String> {
    let mut result = ImportResult::default();
    std::fs::create_dir_all(instance).map_err(|e| e.to_string())?;
    let target = importconv::era_of_version(version);
    let from = |name: &str| source.root.as_ref().map(|r| r.join(name));
    let options_from = source.root.as_deref().and_then(|r| options_file(r, source.feather_layer()));
    let source_options = options_from.as_ref().and_then(|f| std::fs::read(f).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
    let converted = source_options.as_deref().map(|t| importconv::convert_options(t, target));
    if flags.game {
        let label = "Game settings and key binds (options.txt)";
        match &converted {
            None => result.skipped.push(format!("{label} — not found in source")),
            Some(c) => match std::fs::write(instance.join("options.txt"), &c.text) {
                Ok(()) => {
                    let mut line = label.to_string();
                    if c.from != Some(target) && c.keys_translated > 0 {
                        line += &format!(" — {} key binds changed to {version}'s format", c.keys_translated);
                    }
                    result.copied.push(line);
                    if !c.keys_dropped.is_empty() {
                        result.skipped.push(format!("Key binds {version} has no key for, left unbound: {}", c.keys_dropped.join(", ")));
                    }
                }
                Err(e) => result.skipped.push(format!("{label} — {e}")),
            },
        }
    }
    if flags.optifine {
        if target == Era::Legacy {
            copy_file(from("optionsof.txt"), &instance.join("optionsof.txt"), "OptiFine settings (optionsof.txt)", &mut result);
        } else if from("optionsof.txt").is_some_and(|f| f.is_file()) {
            result.skipped.push(format!("OptiFine settings — {version} does not use OptiFine"));
        }
    }
    if flags.servers {
        copy_file(from("servers.dat"), &instance.join("servers.dat"), "Server list (servers.dat)", &mut result);
    }
    if flags.packs {
        let applied = converted.as_ref().map(|c| c.packs.clone()).unwrap_or_default();
        if !flags.game {
            // the pack order lives in options.txt: put just those two lines in
            if let Some(c) = &converted {
                let lines: Vec<(String, String)> = c
                    .text
                    .lines()
                    .filter_map(|l| l.split_once(':'))
                    .filter(|(k, _)| *k == "resourcePacks" || *k == "incompatibleResourcePacks")
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
                if !lines.is_empty() {
                    if let Err(e) = set_keys(&instance.join("options.txt"), &lines) {
                        result.skipped.push(format!("Applied resource packs — {e}"));
                    }
                }
            }
        }
        match source.root.as_ref().map(|r| r.join("resourcepacks")) {
            Some(dir) if dir.is_dir() => import_packs(&dir, &instance.join("resourcepacks"), &applied, &source.client, &mut result),
            _ if applied.is_empty() => {}
            _ => result.skipped.push(format!("Resource packs — {} has packs applied but no resourcepacks folder", source.client)),
        }
    }
    if flags.worlds {
        if let Some(dir) = source.root.as_ref().map(|r| r.join("saves")).filter(|d| d.is_dir()) {
            import_worlds(&dir, &instance.join("saves"), &source.client, &mut result);
        }
    }
    let flipped = enforce_after_import(instance, flags.game && target == Era::Legacy, flags.optifine && target == Era::Legacy);
    if !flipped.is_empty() {
        result.copied.push(format!("Performance settings Sour keeps on, switched back on: {}", flipped.join(", ")));
    }
    Ok(result)
}

/// Do two paths reach the same folder (through any junction or link)?
fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) if cfg!(windows) => x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase(),
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Copy a file or a folder, folders recursively. Never follows a link out of the tree it was asked to copy
/// (a link inside a pack or world is skipped). `skip` names files left behind (a world's `session.lock`).
fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> std::io::Result<u64> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        return Ok(0);
    }
    if meta.is_file() {
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        return std::fs::copy(from, to);
    }
    std::fs::create_dir_all(to)?;
    let mut bytes = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name();
        if skip.iter().any(|s| name.to_string_lossy() == *s) {
            continue;
        }
        bytes += copy_tree(&e.path(), &to.join(&name), skip)?;
    }
    Ok(bytes)
}

/// Every pack the source has (files and pack folders, any subfolder a player sorted them into) into the target,
/// keeping its name so the applied list still finds it. A pack whose name is already in the target is left as it
/// is - the shared folder is every profile's, and its copy may be the newer one.
pub fn import_packs(src: &Path, dst: &Path, applied: &[String], client: &str, result: &mut ImportResult) {
    let order = if applied.is_empty() { String::new() } else { format!(", applied in {client}'s order: {}", applied.join(", ")) };
    if same_folder(src, dst) {
        result.copied.push(format!("Resource packs — already in the shared folder{order}"));
    } else {
        let _ = std::fs::create_dir_all(dst);
        let (mut copied, mut kept, mut failed) = (0, 0, Vec::new());
        for e in std::fs::read_dir(src).into_iter().flatten().flatten() {
            let name = e.file_name();
            let to = dst.join(&name);
            if std::fs::symlink_metadata(&to).is_ok() {
                kept += 1;
                continue;
            }
            match copy_tree(&e.path(), &to, &[]) {
                Ok(_) => copied += 1,
                Err(err) => failed.push(format!("{} ({err})", name.to_string_lossy())),
            }
        }
        let kept = if kept > 0 { format!(", {kept} already here") } else { String::new() };
        result.copied.push(format!("Resource packs — {copied} copied{kept}{order}"));
        if !failed.is_empty() {
            result.skipped.push(format!("Resource packs that could not be copied: {}", failed.join(", ")));
        }
    }
    let missing: Vec<&String> = applied.iter().filter(|p| !dst.join(p).exists()).collect();
    if !missing.is_empty() {
        result.skipped.push(format!(
            "Applied in {client} but not on this PC, so left out: {}",
            missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
}

/// Every world (a folder with a `level.dat`) into the target. A name already taken there by a DIFFERENT world
/// comes across as "Name (from Dawn)"; the same world (byte-identical `level.dat`) is not copied twice.
pub fn import_worlds(src: &Path, dst: &Path, client: &str, result: &mut ImportResult) {
    if same_folder(src, dst) {
        result.copied.push("Worlds — already in the shared saves folder".into());
        return;
    }
    let _ = std::fs::create_dir_all(dst);
    // the same world, whatever its folder is called: the same level.dat (a copy's time is not kept on every OS)
    let stamp = |p: &Path| std::fs::read(p.join("level.dat")).ok();
    let (mut copied, mut failed): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for e in std::fs::read_dir(src).into_iter().flatten().flatten() {
        let from = e.path();
        if !from.join("level.dat").is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let mut to = dst.join(&name);
        if std::fs::symlink_metadata(&to).is_ok() {
            if stamp(&to) == stamp(&from) {
                continue; // that very world is already here
            }
            let base = format!("{name} (from {client})");
            to = dst.join(&base);
            let mut n = 2;
            while std::fs::symlink_metadata(&to).is_ok() {
                if stamp(&to) == stamp(&from) {
                    break;
                }
                to = dst.join(format!("{base} {n}"));
                n += 1;
            }
            if std::fs::symlink_metadata(&to).is_ok() {
                continue;
            }
        }
        match copy_tree(&from, &to, &["session.lock"]) {
            Ok(_) => copied.push(to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name)),
            Err(err) => {
                let _ = std::fs::remove_dir_all(&to); // a half copy is not a world
                failed.push(format!("{name} ({err})"));
            }
        }
    }
    if !copied.is_empty() {
        result.copied.push(format!("Worlds — {} copied: {}", copied.len(), copied.join(", ")));
    }
    if !failed.is_empty() {
        result.skipped.push(format!("Worlds that could not be copied: {}", failed.join(", ")));
    }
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
            if let Some(dx) = e.dx.filter(|_| e.fx.is_some()) {
                props.put(&format!("{hud}dx"), dx.to_string());
            }
            if let Some(dy) = e.dy.filter(|_| e.fy.is_some()) {
                props.put(&format!("{hud}dy"), dy.to_string());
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

pub fn write_receipt(instance: &Path, source: &Source, source_profile: &str, flags: &Flags, result: &ImportResult, version: &str) {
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
        "asked: gameSettings={} optifine={} servers={} hudLayout={} resourcePacks={} worlds={} extraMods={}\n",
        flags.game, flags.optifine, flags.servers, flags.hud, flags.packs, flags.worlds, flags.mods
    );
    text += &format!("made for: {version}\n");
    if let Some(f) = source.root.as_deref().and_then(|r| options_file(r, source.feather_layer())) {
        text += &format!("settings read from: {}\n", f.display());
    }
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

    // ---- fixtures: one fake install per client, laid out as each one really is ----

    const LEGACY_OPTS: &str = "fov:0.25\nguiScale:2\nresourcePacks:[\"Low.zip\",\"High Pack\"]\nincompatibleResourcePacks:[]\nlang:en_US\nkey_key.attack:-100\nkey_key.forward:17\nkey_key.drop:16\nkey_key.sprint:29\nkey_key.hotbar.1:2\n";
    const MODERN_OPTS: &str = "version:4671\nfov:0.25\nguiScale:2\nresourcePacks:[\"vanilla\",\"fabric\",\"file/Low.zip\",\"file/High Pack\"]\nincompatibleResourcePacks:[\"file/Low.zip\"]\nlang:en_us\nkey_key.attack:key.mouse.left\nkey_key.forward:key.keyboard.w\nkey_key.drop:key.keyboard.q\nkey_key.sprint:key.keyboard.left.control\nkey_key.hotbar.1:key.keyboard.1\n";

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// A game folder: options (at `options_at`), servers.dat, two packs (a zip and a folder pack), one world.
    fn game_folder(root: &Path, options_at: &str, options: &str) {
        put(&root.join(options_at), options);
        put(&root.join("servers.dat"), "\u{a}SERVERS");
        put(&root.join("optionsof.txt"), "ofFastMath:true\n");
        put(&root.join("resourcepacks").join("Low.zip"), "zip");
        put(&root.join("resourcepacks").join("High Pack").join("pack.mcmeta"), "{\"pack\":{\"pack_format\":1}}");
        put(&root.join("saves").join("Bridge Practice").join("level.dat"), "LEVEL-A");
        put(&root.join("saves").join("Bridge Practice").join("session.lock"), "lock");
    }

    fn key(text: &str, k: &str) -> String {
        text.lines().find_map(|l| l.strip_prefix(&format!("{k}:"))).unwrap_or("").to_string()
    }

    /// Import `source` into a fresh instance on `version` and check every item the task names.
    fn check_import(source: &Source, version: &str, instance: &Path, expect_copies: bool) -> ImportResult {
        let r = run_import(instance, source, "", "Imported", &Flags::all(), instance, version).unwrap();
        let opts = std::fs::read_to_string(instance.join("options.txt")).unwrap();
        let legacy = importconv::era_of_version(version) == Era::Legacy;
        // keybinds in the version's own shape
        assert_eq!(key(&opts, "key_key.forward"), if legacy { "17" } else { "key.keyboard.w" }, "{version}\n{opts}");
        assert_eq!(key(&opts, "key_key.attack"), if legacy { "-100" } else { "key.mouse.left" });
        assert_eq!(key(&opts, "key_key.sprint"), if legacy { "29" } else { "key.keyboard.left.control" });
        // packs: applied, in order, in the version's own syntax
        if legacy {
            assert_eq!(key(&opts, "resourcePacks"), "[\"Low.zip\",\"High Pack\"]");
            assert_eq!(key(&opts, "lang"), "en_US");
        } else {
            assert_eq!(key(&opts, "resourcePacks"), "[\"vanilla\",\"file/Low.zip\",\"file/High Pack\"]");
            assert_eq!(key(&opts, "incompatibleResourcePacks"), "[\"file/Low.zip\",\"file/High Pack\"]");
            assert_eq!(key(&opts, "lang"), "en_us");
            assert!(!key(&opts, "version").is_empty());
        }
        // main options
        assert_eq!(key(&opts, "fov"), "0.25");
        assert_eq!(key(&opts, "guiScale"), "2");
        // servers
        assert_eq!(std::fs::read_to_string(instance.join("servers.dat")).unwrap(), "\u{a}SERVERS");
        // OptiFine only where OptiFine runs
        assert_eq!(instance.join("optionsof.txt").is_file(), legacy);
        if expect_copies {
            assert!(instance.join("resourcepacks").join("Low.zip").is_file());
            assert!(instance.join("resourcepacks").join("High Pack").join("pack.mcmeta").is_file());
            assert_eq!(std::fs::read_to_string(instance.join("saves").join("Bridge Practice").join("level.dat")).unwrap(), "LEVEL-A");
            assert!(!instance.join("saves").join("Bridge Practice").join("session.lock").exists());
        }
        assert!(!r.skipped.iter().any(|s| s.contains("not on this PC")), "{:?}", r.skipped);
        r
    }

    const VERSIONS: [&str; 3] = ["1.8.9", "1.21.11", "26.3"];

    #[test]
    fn fixture_lunar_badlion_dawn_into_every_version() {
        let home = tmp("home");
        let app = home.join("AppData").join("Roaming");
        let mc = app.join(".minecraft");
        // Lunar and Badlion both play from .minecraft; Lunar's launcher.json names it
        game_folder(&mc, "options.txt", MODERN_OPTS);
        put(&mc.join("badlion_settings.json"), "{}");
        std::fs::create_dir_all(app.join("Badlion Client")).unwrap();
        let lunar_json = serde_json::json!({ "settings": { "gameDirectory": mc.display().to_string() } }).to_string();
        put(&home.join(".lunarclient").join("settings").join("launcher.json"), &lunar_json);
        // Dawn: a 1.8.9 profile in an Auto Sync group (options in feather/mc_options_v1.txt) and a 26.3 one
        let dawn = app.join(".dawn");
        let profile = |id: &str, name: &str, v: &str| {
            serde_json::json!({ "profile": { "id": id, "name": name, "minecraftVersion": v,
                "settings": { "autoSyncMembership": { "kind": "Member", "groupId": "default" } } } }).to_string()
        };
        put(&dawn.join("profiles").join("dawn-forge-1-8-9").join("profile.json"), &profile("dawn-forge-1-8-9", "Dawn Forge 1.8.9", "1.8.9"));
        put(&dawn.join("profiles").join("dawn-forge-1-8-9").join("private-game-content").join("options.txt"), "fullscreen:false\n");
        put(&dawn.join("profiles").join("dawn-performance").join("profile.json"), &profile("dawn-performance", "Dawn", "26.3"));
        let group = dawn.join("auto-sync").join("groups").join("default");
        game_folder(&group, "feather/mc_options_v1.txt", LEGACY_OPTS);

        let roots = Roots { home: home.clone(), app_data: vec![app.clone()], minecraft: mc.clone() };
        let found = detect_in(&roots);
        let get = |c: &str| found.iter().find(|s| s.client == c).cloned().unwrap();
        assert_eq!(get("Badlion").root.as_deref(), Some(mc.as_path()));
        assert_eq!(get("Lunar").root.as_deref(), Some(mc.as_path()));
        assert_eq!(get("Dawn").root.as_deref(), Some(group.as_path()));
        assert_eq!(get("Dawn").base.as_deref(), Some(dawn.as_path()));
        assert_eq!(options_file(&group, true), Some(group.join("feather").join("mc_options_v1.txt")));
        // a .minecraft with Feather leftovers in it is still read as its own options.txt for Lunar/Badlion
        put(&mc.join("feather").join("mc_options_v2.txt"), LEGACY_OPTS);
        assert_eq!(options_file(&mc, false), Some(mc.join("options.txt")));
        let rows = rows(&found, &[], &home);
        let dawn_row = rows.iter().find(|r| r["client"] == "Dawn").unwrap();
        assert_eq!(dawn_row["version"], "1.8.9");
        assert_eq!(dawn_row["profiles"].as_array().unwrap().len(), 2);
        assert_eq!(dawn_row["profiles"][0]["id"], "dawn-forge-1-8-9");

        for client in ["Lunar", "Badlion", "Dawn"] {
            for v in VERSIONS {
                let inst = tmp(&format!("inst-{client}-{v}"));
                check_import(&get(client), v, &inst, true);
                let _ = std::fs::remove_dir_all(&inst);
            }
        }

        // a second import of the same Dawn world into a folder that already has it copies nothing new,
        // and a DIFFERENT world of the same name comes across renamed
        let inst = tmp("inst-again");
        check_import(&get("Dawn"), "1.8.9", &inst, true);
        let mut r = ImportResult::default();
        import_worlds(&group.join("saves"), &inst.join("saves"), "Dawn", &mut r);
        assert!(r.copied.is_empty(), "{:?}", r.copied);
        put(&inst.join("saves").join("Bridge Practice").join("level.dat"), "LEVEL-OTHER");
        import_worlds(&group.join("saves"), &inst.join("saves"), "Dawn", &mut r);
        assert!(inst.join("saves").join("Bridge Practice (from Dawn)").join("level.dat").is_file());
        assert_eq!(std::fs::read_to_string(inst.join("saves").join("Bridge Practice").join("level.dat")).unwrap(), "LEVEL-OTHER");

        // the sources were only read
        assert_eq!(std::fs::read_to_string(mc.join("options.txt")).unwrap(), MODERN_OPTS);
        assert_eq!(std::fs::read_to_string(group.join("feather").join("mc_options_v1.txt")).unwrap(), LEGACY_OPTS);
        let _ = std::fs::remove_dir_all(&inst);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The instance's packs and saves are links to the shared folder: a client that plays from it copies nothing.
    #[test]
    fn shared_folder_is_not_copied_into_itself() {
        let root = tmp("shared");
        game_folder(&root, "options.txt", LEGACY_OPTS);
        let mut r = ImportResult::default();
        import_packs(&root.join("resourcepacks"), &root.join("resourcepacks"), &["Low.zip".into(), "Gone.zip".into()], "Lunar", &mut r);
        import_worlds(&root.join("saves"), &root.join("saves"), "Lunar", &mut r);
        assert!(r.copied[0].starts_with("Resource packs — already in the shared folder"), "{:?}", r.copied);
        assert_eq!(r.copied[1], "Worlds — already in the shared saves folder");
        assert_eq!(r.skipped, vec!["Applied in Lunar but not on this PC, so left out: Gone.zip".to_string()]);
        assert_eq!(std::fs::read_dir(root.join("saves")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// macOS: .minecraft is `~/Library/Application Support/minecraft`, Dawn and Badlion live under Application
    /// Support, Lunar under `~/.lunarclient` like everywhere else.
    #[test]
    fn fixture_macos_layout() {
        let home = tmp("mac");
        let support = home.join("Library").join("Application Support");
        let mc = support.join("minecraft");
        game_folder(&mc, "options.txt", LEGACY_OPTS);
        std::fs::create_dir_all(support.join("Badlion Client")).unwrap();
        let lunar_json = serde_json::json!({ "settings": { "gameDirectory": mc.display().to_string() } }).to_string();
        put(&home.join(".lunarclient").join("settings").join("launcher.json"), &lunar_json);
        let dawn = support.join(".dawn");
        put(
            &dawn.join("profiles").join("p1").join("profile.json"),
            &serde_json::json!({ "profile": { "id": "p1", "name": "Mine", "minecraftVersion": "1.21.11" } }).to_string(),
        );
        game_folder(&dawn.join("profiles").join("p1").join("private-game-content"), "options.txt", MODERN_OPTS);
        let roots = Roots { home: home.clone(), app_data: vec![support.clone()], minecraft: mc.clone() };
        let found = detect_in(&roots);
        let get = |c: &str| found.iter().find(|s| s.client == c).cloned().unwrap();
        assert_eq!(get("Badlion").root.as_deref(), Some(mc.as_path()));
        assert_eq!(get("Lunar").root.as_deref(), Some(mc.as_path()));
        assert_eq!(get("Vanilla").root.as_deref(), Some(mc.as_path()));
        assert_eq!(get("Dawn").root, Some(dawn.join("profiles").join("p1").join("private-game-content")));
        for v in VERSIONS {
            let inst = tmp(&format!("mac-inst-{v}"));
            check_import(&get("Dawn"), v, &inst, true);
            check_import(&get("Lunar"), v, &inst, false);
            let _ = std::fs::remove_dir_all(&inst);
        }
        if cfg!(target_os = "macos") {
            assert_eq!(super::roots(&home, None).minecraft, mc);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The clients installed on THIS machine, each imported into temp instances on every version. Read-only on
    /// the clients: an instance's resourcepacks/saves is a link to the source's own folder where the source plays
    /// from .minecraft (so nothing is copied into a real install), a plain temp folder otherwise.
    /// `SOUR_IMPORT_REAL=<out dir>` turns it on; it writes each receipt and options.txt there.
    #[test]
    fn real_clients_on_this_machine() {
        let Ok(out) = std::env::var("SOUR_IMPORT_REAL") else { return };
        let out = PathBuf::from(out);
        let home = crate::install::user_home();
        let found = detect(&home, std::env::var("APPDATA").ok().filter(|_| cfg!(windows)).as_deref());
        for s in found.iter().filter(|s| s.root.is_some()) {
            let root = s.root.clone().unwrap();
            for v in VERSIONS {
                let inst = out.join(format!("{}-{v}", s.client));
                let _ = std::fs::remove_dir_all(&inst);
                std::fs::create_dir_all(&inst).unwrap();
                let mc = roots(&home, std::env::var("APPDATA").ok().as_deref()).minecraft;
                if same_folder(&root, &mc) {
                    #[cfg(windows)]
                    for sub in ["resourcepacks", "saves"] {
                        let st = std::process::Command::new("cmd")
                            .args(["/c", "mklink", "/J"])
                            .arg(inst.join(sub).display().to_string().replace('/', "\\"))
                            .arg(mc.join(sub).display().to_string().replace('/', "\\"))
                            .output()
                            .unwrap();
                        assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stdout));
                    }
                }
                let r = run_import(&inst, s, "", "Real", &Flags::all(), &home, v).unwrap();
                write_receipt(&inst, s, "", &Flags::all(), &r, v);
                println!("== {} -> {v}\n  copied: {:?}\n  skipped: {:?}", s.client, r.copied, r.skipped);
            }
        }
    }

    /// OneClient: the shape read off a real install - one shared game folder, one file per HUD element.
    #[test]
    fn fixture_oneclient() {
        let base = tmp("oneclient");
        let mut r = roots(&base, None);
        r.app_data = vec![base.join("data")];
        let mc = base.join("data").join("Polyfrost").join("OneClient").join(".minecraft");
        game_folder(&mc, "options.txt", "guiScale:2\nkey_key.forward:17\nresourcePacks:[]\n");
        let hud = |file: &str, class: &str, section: &str, x: f64, y: f64, more: &str| {
            put(
                &mc.join("config/huds").join(file),
                &format!(
                    r#"{{"hudClass":"org.polyfrost.{class}","section":{{"value":"{section}"}},"relativeX":{x},"relativeY":{y},"customScale":1.0,"hidden":false{more}}}"#
                ),
            )
        };
        hud("a-fps.json", "evergreenhud.client.hud.FpsHud", "TopLeft", 8.0, 6.0, r#","showBackground":true,"bgColor":-2147483648,"bgRadius":4.0,"textColor":-1"#);
        hud("b-cps.json", "evergreenhud.client.hud.CpsHud", "BottomRight", 5.0, 7.0, r#","showBackground":false"#);
        hud("c-ping.json", "evergreenhud.client.hud.PingHud", "Center", 8.0, -24.0, "");
        hud("d-fps2.json", "evergreenhud.client.hud.FpsHud", "TopRight", 1.0, 1.0, "");
        hud("e-memory.json", "evergreenhud.client.hud.MemoryHud", "TopRight", 90.0, 4.0, r#","snapEdgeX":{"value":"Start"}"#);
        hud("f-board.json", "vanillahud.hud.ScoreboardHud", "CenterRight", 0.0, 0.0, "");
        put(&mc.join("config/huds/g-broken.json"), "{ not json");
        put(&mc.join("config/hud-registry.json"), r#"{"knownHuds":["org.polyfrost.evergreenhud.client.hud.FpsHud"]}"#);
        put(&mc.join("config/polytime.json"), r#"{"isEnabled":true,"isIrlTime":false,"time":12.0}"#);
        put(&mc.join("config/polysprint.json"), r#"{"isEnabled":true,"toggleSprint":true,"toggleSneak":false}"#);
        put(&mc.join("config/damagetint.json"), r#"{"enabled":true,"colorV2":{"value":[255,0,16,77]}}"#);

        let found = detect_in(&r);
        let source = found.iter().find(|s| s.client == "OneClient").unwrap();
        let one = mc.with_file_name("clusters");
        assert_eq!(rows(&found, &[], &base).iter().find(|r| r["client"] == "OneClient").unwrap()["profiles"], json!([]), "no versions yet: one import, as before");
        for v in ["1.8.9 Fabric", "1.21.11 Fabric", "26.3 Fabric", "26.2 Fabric"] {
            std::fs::create_dir_all(one.join(v)).unwrap();
        }
        assert_eq!(oneclient_versions(&mc), ["1.8.9", "1.21.11", "26.3"]);
        put(&one.join("26.3 Fabric/logs/latest.log"), "x");
        assert_eq!(oneclient_versions(&mc), ["26.3", "1.8.9", "1.21.11"], "the one played last first");
        assert_eq!(source.root.as_deref(), Some(mc.as_path()));
        let l = layout::read_layout("OneClient", &mc, "", &base);
        let at = |id: &str| {
            let e = l.elements.iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id}"));
            (e.enabled, e.anchor.clone().unwrap_or_default(), e.fx, e.px, e.dx, e.fy, e.py, e.dy)
        };
        assert_eq!(at("fps"), (Some(true), "TOP_LEFT".into(), None, Some(8), None, None, Some(6), None), "the first copy wins");
        assert_eq!(at("cps"), (Some(true), "BOTTOM_RIGHT".into(), None, Some(5), None, None, Some(7), None));
        assert_eq!(at("ping"), (Some(true), "TOP_LEFT".into(), Some(0.5), None, Some(-22), Some(0.5), None, Some(-33)), "centred on its own middle");
        assert_eq!(at("memory").3, Some(10), "held by its left edge 90 from the right, 80 wide");
        assert_eq!(at("scoreboard"), (Some(true), "TOP_RIGHT".into(), None, Some(0), None, Some(0.5), None, Some(-70)));
        assert_eq!(at("keystrokes").0, Some(false), "not on their screen, so not on ours");
        assert_eq!(at("time_changer").0, Some(true));
        assert_eq!(at("toggle_movement").0, Some(true));
        let set = |k: &str| l.settings.0.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        assert_eq!(set("fps.background_color"), Some("#80000000"));
        assert_eq!(set("fps.text_color"), Some("#FFFFFFFF"));
        assert_eq!(set("cps.background"), Some("false"));
        assert_eq!(set("time_changer.custom_ticks"), Some("6000"), "noon");
        assert_eq!(set("hit_color.color"), Some("#4DFF0010"));
        assert!(l.skipped.iter().any(|s| s.contains("g-broken.json")), "{:?}", l.skipped);
        let inst = base.join("made");
        run_import(&inst, source, "", "From OneClient", &Flags::all(), &base, "1.8.9").unwrap();
        assert!(inst.join("config/sourclient-migration.properties").is_file());
        assert_eq!(key(&std::fs::read_to_string(inst.join("options.txt")).unwrap(), "guiScale"), "2");
    }

    /// HUD layout: staged for every version with a reader (1.8.9, 1.21.11, 26.3), and Dawn's explicit
    /// on/off states read out of `feather/configuration` (only changed keys, as strings).
    #[test]
    fn hud_layout_staged_for_modern_and_dawn_states() {
        let mig = |inst: &Path| std::fs::read_to_string(inst.join("config").join(MIGRATION_FILE)).unwrap_or_default();
        // Lunar: a mods.json in the game folder
        let lunar = tmp("hud-lunar");
        game_folder(&lunar, "options.txt", LEGACY_OPTS);
        put(&lunar.join("mods.json"), r#"{"fps":{"enabled":false},"cps":{"enabled":true},"notAMod":{"enabled":true}}"#);
        for v in VERSIONS {
            let inst = tmp(&format!("hud-lunar-{v}"));
            let r = run_import(&inst, &Source::new("Lunar", Some(lunar.clone())), "", "Imported", &Flags::all(), &inst, v).unwrap();
            let m = mig(&inst);
            assert!(m.contains("module.fps=false") && m.contains("module.cps=true"), "{v}: {m}");
            assert!(r.copied.iter().any(|c| c.starts_with("HUD layout + mod settings")), "{v}: {:?}", r.copied);
            assert!(!r.skipped.iter().any(|s| s.contains("does not take HUD layouts")), "{v}: {:?}", r.skipped);
            let _ = std::fs::remove_dir_all(&inst);
        }
        // a version with no reader gets nothing staged, and says so
        let inst = tmp("hud-lunar-1201");
        let r = run_import(&inst, &Source::new("Lunar", Some(lunar.clone())), "", "Imported", &Flags::all(), &inst, "1.20.1").unwrap();
        assert!(mig(&inst).is_empty());
        assert!(r.skipped.iter().any(|s| s.contains("1.20.1 does not take HUD layouts")), "{:?}", r.skipped);
        let _ = std::fs::remove_dir_all(&inst);

        // Dawn: an Auto Sync group folder with Dawn's own config, abridged from the real file
        let home = tmp("hud-dawn");
        let dawn = home.join(".dawn");
        put(
            &dawn.join("profiles").join("p1").join("profile.json"),
            &serde_json::json!({ "profile": { "id": "p1", "name": "Dawn Forge 1.8.9", "minecraftVersion": "1.8.9",
                "settings": { "autoSyncMembership": { "kind": "Member", "groupId": "default" } } } }).to_string(),
        );
        let group = dawn.join("auto-sync").join("groups").join("default");
        game_folder(&group, "feather/mc_options_v1.txt", LEGACY_OPTS);
        let conf = group.join("feather").join("configuration");
        put(&conf.join("current.profile"), "Default");
        put(
            &conf.join("profiles").join("Default.json"),
            r#"{"**SelectedPresets**":{"module":{"id":"default","version":1,"fallback":false}},
                "tablist":{"**ArbitraryData**":{}},
                "fps":{"**ArbitraryData**":{},"hudAnchor":"top_center","hudRelativeY":"176.0"},
                "toggleSprint":{"**ArbitraryData**":{},"enabled":"false"},
                "cps":{"**ArbitraryData**":{},"enabled":"true"},
                "someDawnOnlyMod":{"**ArbitraryData**":{},"enabled":"true"}}"#,
        );
        let roots = Roots { home: home.clone(), app_data: vec![home.clone()], minecraft: home.join("none") };
        let src = detect_in(&roots).into_iter().find(|s| s.client == "Dawn").unwrap();
        for v in VERSIONS {
            let inst = tmp(&format!("hud-dawn-{v}"));
            let r = run_import(&inst, &src, "p1", "Imported", &Flags::all(), &inst, v).unwrap();
            let m = mig(&inst);
            assert!(m.contains("module.toggle_movement=false") && m.contains("module.cps=true"), "{v}: {m}");
            assert!(!m.contains("module.fps"), "{m}");
            assert!(m.contains("migration.source=Dawn") && m.contains("migration.profile=Default"), "{m}");
            assert!(r.skipped.iter().any(|s| s == "HUD positions from Dawn are not carried yet (fps)"), "{:?}", r.skipped);
            let _ = std::fs::remove_dir_all(&inst);
        }
        // no Dawn config at all: one plain line, nothing staged
        std::fs::remove_dir_all(&conf).unwrap();
        let inst = tmp("hud-dawn-none");
        let r = run_import(&inst, &src, "p1", "Imported", &Flags::all(), &inst, "1.8.9").unwrap();
        assert!(mig(&inst).is_empty());
        assert!(r.skipped.iter().any(|s| s == "HUD layout — no Dawn mod settings found for this profile"), "{:?}", r.skipped);
        let _ = std::fs::remove_dir_all(&inst);
        let _ = std::fs::remove_dir_all(&lunar);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// One import, for a real launch of the result: `SOUR_IMPORT_ONE = {"client", "root", "instance", "version"}`, plus an
    /// optional `"profile"` (the source's mod profile; blank = its active one) and `"packs"` / `"worlds"` = false.
    /// Writes the receipt beside the converted files and prints what was copied and skipped.
    #[test]
    fn import_one() {
        let Ok(raw) = std::env::var("SOUR_IMPORT_ONE") else { return };
        let cfg: Value = serde_json::from_str(&raw).unwrap();
        let s = |k: &str| cfg[k].as_str().unwrap().to_string();
        let source = Source::new(&s("client"), Some(PathBuf::from(s("root"))));
        let instance = PathBuf::from(s("instance"));
        let home = std::env::temp_dir();
        let profile = cfg["profile"].as_str().unwrap_or("").to_string();
        // "packs": false / "worlds": false skip the two copies that can run to tens of GB.
        let flags = Flags { packs: cfg["packs"] != Value::Bool(false), worlds: cfg["worlds"] != Value::Bool(false), ..Flags::all() };
        let r = run_import(&instance, &source, &profile, "Imported", &flags, &home, &s("version")).unwrap();
        write_receipt(&instance, &source, &profile, &flags, &r, &s("version"));
        println!("IMPORT_ONE copied: {:?}\nIMPORT_ONE skipped: {:?}", r.copied, r.skipped);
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
            let source = Source::new(
                c["client"].as_str().unwrap_or("null"),
                (!root.is_empty()).then(|| PathBuf::from(crate::appearance::java_path(root))),
            );
            let profile = c["profile"].as_str().unwrap_or("");
            let on = |k: &str| c[k] != Value::Bool(false);
            let flags = Flags {
                game: on("gameSettings"),
                optifine: on("optifine"),
                servers: on("servers"),
                hud: on("hudLayout"),
                packs: on("resourcePacks"),
                worlds: on("worlds"),
                mods: false,
            };
            let instance = PathBuf::from(s("instances")).join(i.to_string());
            match run_import(&instance, &source, profile, c["name"].as_str().unwrap_or("null"), &flags, &home, "1.8.9") {
                Ok(r) => {
                    write_receipt(&instance, &source, profile, &flags, &r, "1.8.9");
                    imports.push(json!({ "copied": r.copied, "skipped": r.skipped }));
                }
                Err(e) => imports.push(json!({ "error": format!("Import failed: {e}") })),
            }
        }
        std::fs::write(s("out"), json!({ "sources": rows, "imports": imports }).to_string()).unwrap();
        println!("PARITY ok");
    }
}
