//! The Settings page's "Sour Client" tab: `settings.data`, `settings.set`, `settings.reset`,
//! `settings.selectJava`.
//!
//! Sour Gold comes from meinfo.rs (the backend's cached `/me`) and the launcher version from the build. Start
//! with Windows is the HKCU Run key, written with `reg`, for the shell's own exe.

use crate::state::StateHub;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager};

/// The game resolutions offered.
const RESOLUTIONS: [&str; 6] = ["Auto", "1920x1080", "1600x900", "1366x768", "1280x720", "Custom"];
/// What the launcher does when a game starts: stored key, label.
const LAUNCH_ACTIONS: [(&str, &str); 4] =
    [("keep_open", "Keep open"), ("minimize", "Minimize launcher"), ("tray", "Hide to system tray"), ("close", "Fully close launcher")];
/// The switches: key, label, hint.
const TOGGLES: [(&str, &str, &str); 5] = [
    ("autoUpdateLauncher", "Auto-update launcher", "Install new launcher builds on start"),
    ("verifyOnLaunch", "Verify files on launch", "Read every game file through before starting. Off, only new or changed files are checked"),
    ("discordRpc", "Discord Rich Presence", "Show your server and profile on Discord"),
    ("startOnBoot", if cfg!(windows) { "Start with Windows" } else { "Start on sign-in" }, "Open Sour Client when you sign in"),
    ("multiInstance", "Run more than one game", "Keep a second window open on another profile and account"),
];
#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "SourClient";

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_SETTINGS").map(|v| v == "1").unwrap_or(false)
}

/// The facts the page needs besides state.json, plus whether Start with Windows can be offered.
#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub gold: bool,
    pub version: String,
    /// A Java version for the Java line (blank names none), and whether a `runtime/bin/java.exe` sits beside the
    /// exe. The rest of the Java line depends on the Java path, which this page changes, so it is drawn here.
    pub java_version: String,
    pub bundled_runtime: bool,
    pub startup_supported: bool,
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !enabled() || !matches!(action, "settings.data" | "settings.set" | "settings.reset" | "settings.selectJava") {
        return None;
    }
    let facts = facts(app).await;
    let state = || app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    // The Run key is the authority, not state.json: an entry removed in
    // Task Manager's Startup tab reads off here too, and a stored true never silently re-adds it.
    if cfg!(windows) {
        let registered = startup_registered();
        if state()["settings"]["startOnBoot"].as_bool().unwrap_or(false) != registered {
            if let Err(e) = crate::actions::set_many(app, vec![(vec!["settings".into(), "startOnBoot".into()], Value::from(registered))]).await {
                return Some(Err(e));
            }
        }
    }
    let answer = match action {
        "settings.data" => Ok(Value::Object(data(&state(), &facts))),
        "settings.set" => {
            let key = text_or(request, "key", "");
            let changes = apply(&key, &request["value"], &state(), &facts, &set_startup);
            if let Err(e) = crate::actions::set_many(app, changes).await {
                return Some(Err(e));
            }
            Ok(Value::Object(data(&state(), &facts)))
        }
        "settings.reset" => {
            if let Err(e) = crate::actions::set_many(app, reset()).await {
                return Some(Err(e));
            }
            Ok(Value::Object(data(&state(), &facts)))
        }
        _ => {
            // The picker is modal: answer now, push the page when the player picks.
            let app = app.clone();
            std::thread::spawn(move || choose_java(&app, facts));
            Ok(json!({ "ok": true }))
        }
    };
    Some(answer.map(|v| v.to_string()))
}

async fn facts(app: &AppHandle) -> Facts {
    let mut f = Facts { startup_supported: startup_supported(), ..Default::default() };
    // Gold from meinfo.rs, the launcher version from tauri.conf.json; "bundled" means a runtime\bin\java.exe beside
    // the exe (an old install).
    let _ = app;
    f.gold = crate::meinfo::theme_gold(app);
    f.version = crate::meinfo::VERSION.to_string();
    f.bundled_runtime = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("runtime").join("bin").join("java.exe").is_file())).unwrap_or(false);
    f
}

/// The `settings.data` answer.
pub(crate) fn data(state: &Value, facts: &Facts) -> Map<String, Value> {
    let s = &state["settings"];
    let mut out = Map::new();
    out.insert("ok".into(), Value::from(true));
    let resolution = game_resolution(s);
    let preset = RESOLUTIONS.contains(&resolution.as_str()) && resolution != "Custom";
    out.insert("resolutions".into(), json!(RESOLUTIONS));
    out.insert("resolution".into(), Value::from(if preset { resolution.clone() } else { "Custom".into() }));
    out.insert("customResolution".into(), Value::from(if preset { String::new() } else { resolution }));
    out.insert("launchActions".into(), json!(LAUNCH_ACTIONS.iter().map(|(_, l)| *l).collect::<Vec<_>>()));
    let action = launch_action(s);
    let label = LAUNCH_ACTIONS.iter().find(|(k, _)| *k == action).map(|(_, l)| *l).unwrap_or(LAUNCH_ACTIONS[1].1);
    out.insert("launchAction".into(), Value::from(label));
    out.insert("javaPath".into(), Value::from(java_path(s)));
    out.insert("javaNotice".into(), Value::from(java_notice(s, facts)));
    let active = active_profile(state);
    out.insert("fullscreen".into(), Value::from(active.map(|p| p["fullscreen"] == Value::Bool(true)).unwrap_or(false)));
    out.insert("fullscreenProfile".into(), active.map(|p| Value::from(profile_name(p))).unwrap_or(Value::Null));
    let mut toggles = vec![];
    for (key, label, hint) in TOGGLES {
        if key == "startOnBoot" && !facts.startup_supported {
            continue;
        }
        let mut t = json!({ "key": key, "label": label, "hint": hint, "on": toggle_value(s, key, facts.gold) });
        if key == "multiInstance" && !facts.gold {
            t["locked"] = Value::from(true);
            t["lockNote"] = Value::from("Sour Gold");
        }
        toggles.push(t);
    }
    out.insert("toggles".into(), Value::from(toggles));
    out.insert("version".into(), Value::from(facts.version.clone()));
    // The three Game rows: default memory, a repair on the next launch, the game log console.
    out.insert("defaultRamMb".into(), Value::from(default_ram_mb(s)));
    out.insert("repairNext".into(), Value::from(flag(s, "repairNextLaunch", false)));
    out.insert("showGameLog".into(), Value::from(flag(s, "showGameLogConsole", false)));
    out
}

/// Memory a NEW profile starts with (profiles.create, imports). 4 GB when never set, as `new_profile` always gave.
pub(crate) fn default_ram_mb(s: &Value) -> i64 {
    snap_default_ram(s["defaultRamMb"].as_i64().unwrap_or(4096))
}

/// The slider's range: 2-12 GB in half-GB steps.
fn snap_default_ram(mb: i64) -> i64 {
    ((mb.clamp(2048, 12288) + 256) / 512) * 512
}

/// The line naming the Java runtime the game will use.
fn java_notice(s: &Value, facts: &Facts) -> String {
    let version = &facts.java_version;
    if facts.bundled_runtime {
        return if java_blank(version) { "Bundled runtime detected".into() } else { format!("Bundled runtime detected \u{2014} Java {version}") };
    }
    if java_trim(&java_path(s)).eq_ignore_ascii_case("java") {
        return if java_blank(version) { "Using the Java on your PATH".into() } else { format!("Using the Java on your PATH \u{2014} Java {version}") };
    }
    "Using the runtime you selected".into()
}

fn toggle_value(s: &Value, key: &str, gold: bool) -> bool {
    match key {
        "autoUpdateLauncher" => flag(s, "autoUpdateLauncher", true),
        "verifyOnLaunch" => flag(s, "verifyFilesOnLaunch", false),
        "discordRpc" => flag(s, "discordRpcEnabled", true),
        "startOnBoot" => flag(s, "startOnBoot", false),
        "multiInstance" => flag(s, "allowMultipleInstances", false) && gold,
        _ => false,
    }
}

/// One `settings.set`, as state changes. `set_startup` writes the Run key and answers what it ended as.
pub(crate) fn apply(key: &str, raw: &Value, state: &Value, facts: &Facts, set_startup: &dyn Fn(bool) -> bool) -> Vec<(Vec<String>, Value)> {
    let on = *raw == Value::Bool(true);
    let text = text(raw);
    let setting = |k: &str, v: Value| vec![(vec!["settings".to_string(), k.to_string()], v)];
    match key {
        "resolution" if text == "Custom" => vec![],
        "resolution" => setting("gameResolution", Value::from(or_default(&text, "Auto"))),
        "customResolution" => setting("gameResolution", Value::from(or_default(java_trim(&text), "Auto"))),
        "launchAction" => {
            let k = LAUNCH_ACTIONS.iter().find(|(_, l)| l.eq_ignore_ascii_case(java_trim(&text))).map(|(k, _)| *k).unwrap_or("minimize");
            let mut v = setting("launchAction", Value::from(k));
            v.extend(setting("keepLauncherOpen", Value::from(k == "keep_open")));
            v
        }
        "javaPath" => setting("javaPath", Value::from(or_default(java_trim(&text), "java"))),
        "fullscreen" => {
            let Some(mut profiles) = state["profiles"].as_array().cloned() else { return vec![] };
            let Some(i) = active_index(state, &profiles) else { return vec![] };
            profiles[i]["fullscreen"] = Value::from(on);
            vec![(vec!["profiles".to_string()], Value::from(profiles))]
        }
        "autoUpdateLauncher" => setting("autoUpdateLauncher", Value::from(on)),
        "autoUpdateVersions" => setting("autoUpdateVersions", Value::from(on)),
        "verifyOnLaunch" => setting("verifyFilesOnLaunch", Value::from(on)),
        "repairOnLaunch" => setting("repairCorruptedFilesOnLaunch", Value::from(on)),
        "showGameLogConsole" => setting("showGameLogConsole", Value::from(on)),
        "defaultRamMb" => match raw.as_f64().or_else(|| java_trim(&text).parse::<f64>().ok()) {
            Some(mb) => setting("defaultRamMb", Value::from(snap_default_ram(mb as i64))),
            None => vec![],
        },
        // One full repair (run.rs quick_repair + every file read through) on the next launch; play.rs clears it.
        "repairNext" => setting("repairNextLaunch", Value::from(on)),
        "discordRpc" => setting("discordRpcEnabled", Value::from(on)),
        "optifineDownload" => setting("optifineAutoDownloadAccepted", Value::from(on)),
        "startOnBoot" => setting("startOnBoot", Value::from(set_startup(on))),
        "multiInstance" => setting("allowMultipleInstances", Value::from(on && facts.gold)),
        other => {
            slog!("[SourWeb] unknown setting: {other}");
            vec![]
        }
    }
}

/// "Restore every setting": the values the launcher SHIPS with (Start with Windows deliberately left as it is).
/// Auto-update (launcher and versions) and the OptiFine consent come back ON, as on a fresh install
/// (statestore.rs migrate, default-state.json); the test below holds reset() to the shipped template.
pub(crate) fn reset() -> Vec<(Vec<String>, Value)> {
    [
        ("gameResolution", json!("Auto")),
        ("javaPath", json!("java")),
        ("launchAction", json!("minimize")),
        ("keepLauncherOpen", json!(false)),
        ("autoUpdateLauncher", json!(true)),
        ("autoUpdateVersions", json!(true)),
        ("verifyFilesOnLaunch", json!(false)),
        ("repairCorruptedFilesOnLaunch", json!(false)),
        ("showGameLogConsole", json!(false)),
        ("discordRpcEnabled", json!(true)),
        ("optifineAutoDownloadAccepted", json!(true)),
        ("allowMultipleInstances", json!(false)),
    ]
    .into_iter()
    .map(|(k, v)| (vec!["settings".to_string(), k.to_string()], v))
    .collect()
}

fn choose_java(app: &AppHandle, facts: Facts) {
    {
        let current = java_path(&app.state::<StateHub>().get(&["settings"]).unwrap_or(Value::Null));
        let start = if java_blank(&current) || java_trim(&current).eq_ignore_ascii_case("java") {
            None
        } else {
            std::path::Path::new(&current).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned())
        };
        let owner = crate::shots::owner(&app);
        let picked = match crate::shots::win::pick_file(owner, "Select Java runtime", start.as_deref(), if cfg!(windows) { &["exe", "bat", "cmd"][..] } else { &[] }) {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(e) => {
                slog!("[settings] the Java picker failed: {e}");
                return;
            }
        };
        if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, vec![(vec!["settings".into(), "javaPath".into()], Value::from(picked))])) {
            slog!("[settings] could not save the Java path: {e}");
            return;
        }
        let mut payload = data(&app.state::<StateHub>().get(&[]).unwrap_or(Value::Null), &facts);
        payload.insert("type".into(), Value::from("settings"));
        app.state::<crate::PushQueue>().push(app, Value::Object(payload));
    }
}

/// Windows, and this process is a launcher exe (never a bare JVM).
#[cfg(windows)]
fn startup_supported() -> bool {
    launcher_exe().is_some()
}

/// Linux: an XDG autostart entry, which every desktop that has a session (GNOME, KDE, Cinnamon, XFCE, MATE)
/// runs at sign-in. Only for the AppImage: its own path is the one thing that survives an update, where the
/// exe inside it lives in a mount that is gone the moment it exits.
#[cfg(not(any(windows, target_os = "macos")))]
fn startup_supported() -> bool {
    appimage().is_some()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn appimage() -> Option<std::path::PathBuf> {
    std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).filter(|p| p.is_file())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn autostart_file() -> std::path::PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| crate::install::user_home().join(".config"));
    config.join("autostart").join("sourclient.desktop")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn startup_registered() -> bool {
    autostart_file().is_file()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn set_startup(enabled: bool) -> bool {
    let file = autostart_file();
    if !enabled {
        let _ = std::fs::remove_file(&file);
        return false;
    }
    let Some(image) = appimage() else { return false };
    // Exec quoting per the Desktop Entry spec: the path in double quotes, with ", `, $ and \ escaped.
    let mut quoted = String::from("\"");
    for c in image.to_string_lossy().chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    let entry = format!("[Desktop Entry]\nType=Application\nName=Sour Client\nExec={quoted}\nX-GNOME-Autostart-enabled=true\nTerminal=false\n");
    file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&file, entry).is_ok()
}

/// macOS: a LaunchAgent, which launchd runs at sign-in. Only for the installed .app (install.rs `install_dir`), so a
/// dev build never registers itself; the path is the exe inside the bundle, which an update replaces in place.
#[cfg(target_os = "macos")]
fn startup_supported() -> bool {
    crate::install::install_dir().is_some()
}

#[cfg(target_os = "macos")]
fn launch_agent() -> std::path::PathBuf {
    crate::install::user_home().join("Library").join("LaunchAgents").join("com.sourclient.launcher.plist")
}

#[cfg(target_os = "macos")]
fn startup_registered() -> bool {
    launch_agent().is_file()
}

#[cfg(target_os = "macos")]
fn set_startup(enabled: bool) -> bool {
    let file = launch_agent();
    if !enabled {
        let _ = std::fs::remove_file(&file);
        return false;
    }
    if crate::install::install_dir().is_none() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let xml = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plist = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
            "<plist version=\"1.0\">\n<dict>\n",
            "<key>Label</key><string>com.sourclient.launcher</string>\n",
            "<key>ProgramArguments</key><array><string>{}</string></array>\n",
            "<key>RunAtLoad</key><true/>\n",
            "</dict>\n</plist>\n"
        ),
        xml(&exe.to_string_lossy())
    );
    file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&file, plist).is_ok()
}

#[cfg(windows)]
fn launcher_exe() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = exe.file_name()?.to_string_lossy().to_lowercase();
    (name.ends_with(".exe") && name != "java.exe" && name != "javaw.exe" && exe.is_file()).then_some(exe)
}

/// The Run key names anything for us.
#[cfg(windows)]
fn startup_registered() -> bool {
    reg(&["query", RUN_KEY, "/v", VALUE_NAME]) == 0
}

/// Write or remove the Run key: the state actually reached.
#[cfg(windows)]
fn set_startup(enabled: bool) -> bool {
    if !enabled {
        reg(&["delete", RUN_KEY, "/v", VALUE_NAME, "/f"]);
        return false;
    }
    let Some(exe) = launcher_exe() else { return false };
    let value = format!("\"{}\"", exe.display());
    reg(&["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &value, "/f"]) == 0
}

#[cfg(windows)]
fn reg(args: &[&str]) -> i32 {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.status().ok().and_then(|s| s.code()).unwrap_or(-1)
}

/// The stored game resolution / Java path / launch action, with their defaults.
fn game_resolution(s: &Value) -> String {
    or_default(&text(&s["gameResolution"]), "Auto")
}

fn java_path(s: &Value) -> String {
    or_default(&text(&s["javaPath"]), "java")
}

fn launch_action(s: &Value) -> String {
    let v = java_trim(&text(&s["launchAction"])).to_lowercase();
    if LAUNCH_ACTIONS.iter().any(|(k, _)| *k == v) {
        v
    } else if flag(s, "keepLauncherOpen", false) {
        "keep_open".into()
    } else {
        "minimize".into()
    }
}

fn flag(s: &Value, key: &str, fallback: bool) -> bool {
    s[key].as_bool().unwrap_or(fallback)
}

fn active_index(state: &Value, profiles: &[Value]) -> Option<usize> {
    let id = text(&state["activeProfileId"]);
    profiles.iter().position(|p| text(&p["id"]) == id).or(if profiles.is_empty() { None } else { Some(0) })
}

fn active_profile(state: &Value) -> Option<&Value> {
    let profiles = state["profiles"].as_array()?;
    active_index(state, profiles).map(|i| &profiles[i])
}

fn profile_name(p: &Value) -> String {
    or_default(&text(&p["name"]), "New Profile")
}

fn or_default(v: &str, fallback: &str) -> String {
    if java_blank(v) {
        fallback.to_string()
    } else {
        v.to_string()
    }
}

/// A JSON value as text, "" for null.
fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e7 {
                format!("{f:.1}")
            } else {
                f.to_string()
            }
        }
        other => other.to_string(),
    }
}

fn text_or(request: &Value, key: &str, fallback: &str) -> String {
    match request.get(key) {
        None => fallback.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(v) => text(v),
    }
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn java_blank(s: &str) -> bool {
    s.chars().all(|c| {
        matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}')
            || (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> Value {
        json!({
            "settings": { "gameResolution": "2560x1440", "javaPath": "java", "launchAction": "tray", "autoUpdateLauncher": true,
                "verifyFilesOnLaunch": false, "discordRpcEnabled": true, "startOnBoot": false, "allowMultipleInstances": true },
            "activeProfileId": "b",
            "profiles": [{ "id": "a", "name": "g", "fullscreen": false }, { "id": "b", "name": "Modern", "fullscreen": true }],
        })
    }

    fn never(_: bool) -> bool {
        false
    }

    #[test]
    fn data_reads_like_the_java_tab() {
        let f = Facts { gold: false, version: "1.1.13".into(), java_version: "25.0.2".into(), bundled_runtime: false, startup_supported: false };
        let d = data(&state(), &f);
        assert_eq!(d["javaNotice"], json!("Using the Java on your PATH \u{2014} Java 25.0.2"));
        assert_eq!((d["resolution"].as_str(), d["customResolution"].as_str(), d["launchAction"].as_str()), (Some("Custom"), Some("2560x1440"), Some("Hide to system tray")));
        assert_eq!((d["fullscreen"].as_bool(), d["fullscreenProfile"].as_str()), (Some(true), Some("Modern")));
        let keys: Vec<&str> = d["toggles"].as_array().unwrap().iter().map(|t| t["key"].as_str().unwrap()).collect();
        assert_eq!(keys, vec!["autoUpdateLauncher", "verifyOnLaunch", "discordRpc", "multiInstance"], "Start with Windows hidden when not supported");
        let multi = d["toggles"].as_array().unwrap().iter().find(|t| t["key"] == "multiInstance").unwrap();
        assert_eq!((multi["on"].as_bool(), multi["locked"].as_bool(), multi["lockNote"].as_str()), (Some(false), Some(true), Some("Sour Gold")), "stored true reads off without Gold");
    }

    #[test]
    fn apply_stores_what_java_stores() {
        let f = Facts::default();
        let s = state();
        assert!(apply("resolution", &json!("Custom"), &s, &f, &never).is_empty());
        assert_eq!(apply("customResolution", &json!("  "), &s, &f, &never)[0].1, json!("Auto"));
        assert_eq!(apply("launchAction", &json!(" keep OPEN "), &s, &f, &never), vec![(vec!["settings".into(), "launchAction".into()], json!("keep_open")), (vec!["settings".into(), "keepLauncherOpen".into()], json!(true))]);
        assert_eq!(apply("launchAction", &json!("nonsense"), &s, &f, &never)[0].1, json!("minimize"));
        assert_eq!(apply("multiInstance", &json!(true), &s, &f, &never)[0].1, json!(false), "refused without Gold");
        assert_eq!(apply("startOnBoot", &json!(true), &s, &f, &|on| on)[0].1, json!(true));
        let fs = apply("fullscreen", &json!(false), &s, &f, &never);
        assert_eq!(fs[0].1[1]["fullscreen"], json!(false));
        assert_eq!(apply("discordRpc", &json!("true"), &s, &f, &never)[0].1, json!(false), "only a JSON true is on");
        assert!(apply("whatever", &json!(1), &s, &f, &never).is_empty());
    }

    /// Runs only with SOUR_PARITY_SETTINGS=<cases.json>. Gold off, Start with Windows not supported, the Java
    /// version handed over per case; the launcher version is not compared.
    #[test]
    fn parity_settings() {
        let Ok(cases) = std::env::var("SOUR_PARITY_SETTINGS") else { return };
        let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(cases).unwrap()).unwrap();
        for case in &cases {
            let out = std::path::Path::new(case["out"].as_str().unwrap());
            let mut state: Value = serde_json::from_str(&std::fs::read_to_string(out.join("home/.sourclient/state.json")).unwrap()).unwrap();
            let facts = Facts { java_version: text(&case["javaVersion"]), ..Facts::default() };
            let changes = match case["action"].as_str().unwrap() {
                "settings.set" => apply(&text_or(&case["request"], "key", ""), &case["request"]["value"], &state, &facts, &never),
                "settings.reset" => reset(),
                _ => vec![],
            };
            for (path, value) in changes {
                let mut node = &mut state;
                for k in &path[..path.len() - 1] {
                    node = &mut node[k.as_str()];
                }
                node[path[path.len() - 1].as_str()] = value;
            }
            std::fs::write(out.join("reply.json"), Value::Object(data(&state, &facts)).to_string()).unwrap();
            std::fs::write(out.join("after.json"), json!({ "settings": state["settings"], "profiles": state["profiles"] }).to_string()).unwrap();
        }
        println!("PARITY ok");
    }

    #[test]
    fn reset_restores_what_a_fresh_install_has() {
        let fresh = crate::statestore::fresh_settings_for_test();
        for (path, v) in reset() {
            let key = &path[1];
            if key == "javaPath" || key == "gameResolution" || key == "launchAction" {
                continue; // the template leaves these to the page's own defaults
            }
            assert_eq!(&fresh[key.as_str()], &v, "reset() disagrees with a fresh install on {key}");
        }
    }
}
