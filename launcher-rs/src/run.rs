//! The install pass of a launch, then the launch itself (used by the Play button in play.rs).
//!
//! The steps, in order: links, version, mods, game files, core mods, modpack, OptiFine, tidy, cloaks, exports,
//! roster, readme. Each calls its module's handler and pushes its progress lines.
//!
//! The launch facts come from lfacts.rs, once per launch: the core-mod ask, Gold (the backend's cached plan), the
//! backend URL, the install-layout paths (bundled-mods, the shared .minecraft) and the OptiFine source. The
//! core-mod answer is applied there too (`lfacts::apply_core_answer`).
//!
//! A step that DECLINES (its handler's `Err`) stops the install; the reason goes to the log.

use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;
use tauri::{AppHandle, Manager};

/// How the Rust install ended.
pub enum Installed {
    /// Done: the resolved version id and the facts [`launch`] reuses.
    Done(String, Value),
    /// A step declined. The reason is already in the log.
    Declined,
    /// The launch fails with this message.
    Failed(String),
}

fn log(app: &AppHandle, line: &str) {
    crate::play::emit_line(app, line);
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// A repair's first half: the base folders, then the natives emptied (never through a linked folder).
fn quick_repair(app: &AppHandle, facts: &Value) -> Result<(), String> {
    log(app, "Repairing files\u{2026}");
    let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let id = text(&facts["profileId"]);
    let profile = state["profiles"].as_array().into_iter().flatten().find(|p| text(&p["id"]) == id).cloned().unwrap_or(Value::Null);
    let data = text(&state["settings"]["dataDirectory"]);
    crate::profiles::ensure_base_folders(&data, &profile)?;
    // A file a stuck game still holds must not stop the launch; extract_natives checks what it needs.
    match clear_dir_content(&Path::new(&text(&facts["instance"])).join("natives")) {
        Ok(()) => log(app, "Cleared natives."),
        Err(why) => log(app, &format!("Could not clear natives: {why}")),
    }
    Ok(())
}

/// A folder made if missing, left alone if it is a link, else emptied.
fn clear_dir_content(dir: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Err(_) => return std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display())),
        Ok(m) if m.file_type().is_symlink() => return Ok(()),
        Ok(_) => {}
    }
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let link_or_file = entry.file_type().map(|t| t.is_symlink() || !t.is_dir()).unwrap_or(true);
        let removed = if link_or_file {
            std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))
        } else {
            std::fs::remove_dir_all(&path)
        };
        removed.map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Log how long a step took, then the next step's line.
fn log_step(app: &AppHandle, done: &str, start: Instant, next: Option<&str>) -> Instant {
    log(app, &format!("{done} ({} ms)", start.elapsed().as_millis()));
    // Also into launcher-shell.log: the prep before the game starts is part of boot time, and the progress view
    // keeps none of it.
    crate::slog!("[run] step: {done} in {} ms", start.elapsed().as_millis());
    if let Some(next) = next {
        log(app, next);
    }
    Instant::now()
}

macro_rules! declined {
    ($app:expr, $step:expr, $why:expr) => {{
        let why: String = $why;
        crate::slog!("[run] the {} step stopped ({why})", $step);
        log($app, &format!("The {} step stopped ({why}).", $step));
        return Installed::Declined;
    }};
}

/// `repair`: a quick repair first - base folders, natives emptied, and every
/// game file and core mod read through rather than trusted from the verified-file records.
pub fn install(app: &AppHandle, repair: bool) -> Installed {
    let started = Instant::now();
    let asked: Result<Value, String> = Ok(crate::lfacts::facts(app));
    let facts = match asked {
        Ok(mut f) if f["ok"].as_bool() == Some(true) => {
            if repair {
                if let Err(why) = quick_repair(app, &f) {
                    return Installed::Failed(why);
                }
                f["fullCheck"] = Value::Bool(true);
                f["coreModsAsk"]["verifyAll"] = Value::Bool(true);
            }
            f
        }
        Ok(f) => return Installed::Failed(text(&f["error"])),
        Err(e) => {
            crate::slog!("[run] no launch facts ({e}); install stopped");
            return Installed::Declined;
        }
    };
    let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let profile_id = text(&facts["profileId"]);
    let Some(profile) = state["profiles"].as_array().into_iter().flatten().find(|p| text(&p["id"]) == profile_id).cloned() else {
        crate::slog!("[run] profile {profile_id} not in the launcher's state yet; install stopped");
        return Installed::Declined;
    };
    let name = text(&profile["name"]);
    let instance = text(&facts["instance"]);
    let data_dir = text(&facts["dataDir"]);
    for dir in [Path::new(&data_dir).to_path_buf(), Path::new(&text(&facts["gameRoot"])).to_path_buf(), Path::new(&instance).to_path_buf()] {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return Installed::Failed(format!("{}: {e}", dir.display()));
        }
    }
    // The ask body prepare.rs takes.
    let prepare = |step: &str, extra: Value| -> Value {
        let mut ask = json!({
            "step": step,
            "instance": instance,
            "dataDir": data_dir,
            "bundledRoot": facts["bundledRoot"],
            "profile": { "modpackId": profile["modpackId"], "modLoader": profile["modLoader"], "gameVersion": profile["gameVersion"] },
        });
        if let (Some(map), Some(more)) = (ask.as_object_mut(), extra.as_object()) {
            for (k, v) in more {
                map.insert(k.clone(), v.clone());
            }
        }
        ask
    };
    let run_prepare = |step: &str, extra: Value| -> Result<Vec<String>, String> { crate::prepare::handle_ask(&prepare(step, extra)) };

    // Shared-folder links: their lines go to launch.log, not the progress.
    match run_prepare("links", json!({ "sharedRoot": facts["sharedRoot"] })) {
        Ok(lines) => crate::bsession::launcher_log(&data_dir, "launch.log", &lines),
        Err(why) => declined!(app, "links", why),
    }

    // Version: the loader json installed and the chain on disk; lines live.
    let version_ask = json!({
        "profile": { "name": profile["name"], "gameVersion": profile["gameVersion"], "modLoader": profile["modLoader"] },
        "dataDir": facts["dataDirAbs"],
    });
    let mut live = |line: String| log(app, &line);
    let version_id = match crate::version::handle_ask(&version_ask, &mut live) {
        Ok(answer) => {
            if let Some(error) = answer["error"].as_str().filter(|e| !e.trim().is_empty()) {
                return Installed::Failed(error.to_string());
            }
            match answer["versionId"].as_str().filter(|v| !v.is_empty()) {
                Some(v) => v.to_string(),
                None => declined!(app, "version", "no version id".into()),
            }
        }
        Err(why) => declined!(app, "version", why),
    };
    log(app, &format!("Resolved version: {version_id}"));
    let full_check = facts["fullCheck"].as_bool().unwrap_or(false);
    if full_check {
        log(app, "Checking every game file (Verify files on launch / Repair)...");
    }

    // The mods pass (updates per policy, then auto-fix). Always ok.
    crate::slog!("[run] step: links + version resolved, {} ms since Play", started.elapsed().as_millis());
    let mods_start = Instant::now();
    for line in crate::modlocal::play_pass(app, &prepare("mods", json!({}))) {
        log(app, &line);
    }
    crate::slog!("[run] step: mods pass (update check, auto-fix, list) in {} ms", mods_start.elapsed().as_millis());

    // Game files.
    let check_start = Instant::now();
    let data_abs = text(&facts["dataDirAbs"]);
    let files_ask = json!({
        "gameRoot": facts["gameRoot"],
        "versionId": version_id,
        "fullCheck": full_check,
        "verifiedStore": Path::new(&data_abs).join("cache").join("verified-files.tsv").display().to_string(),
    });
    let mut live = |line: String| log(app, &line);
    match crate::gamefiles::handle_ask(&files_ask, &mut live) {
        Ok(Some(error)) => return Installed::Failed(error),
        Ok(None) => {}
        Err(why) => declined!(app, "game files", why),
    }
    log_step(app, "Game files checked", check_start, None);

    // A beta version's Sour jar (26.3) is not in the installer: fetched for an account on its beta list (betajar.rs).
    let core_ask = &facts["coreModsAsk"];
    let beta_version = core_ask["profile"]["gameVersion"].as_str().unwrap_or("");
    let launcher_state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    for line in crate::betajar::ensure(app, Path::new(&data_abs), beta_version).into_iter()
        .chain(crate::betajar::ensure_modern_beta(app, &launcher_state, Path::new(&data_abs), beta_version)) {
        log(app, &line);
    }

    // Core mods: run here, the answer applied by lfacts.rs (which may fail the launch).
    match crate::coremods::handle_ask(core_ask) {
        Ok(outcome) => {
            if let Err(error) = crate::lfacts::apply_core_answer(app, &outcome.to_json(), &|line| log(app, line)) {
                return Installed::Failed(error);
            }
        }
        Err(why) => declined!(app, "core mods", why),
    }

    // Bundled modpack.
    match run_prepare("modpack", json!({})) {
        Ok(lines) => lines.iter().for_each(|l| log(app, l)),
        Err(why) => declined!(app, "modpack", why),
    }

    let mut step_start = Instant::now();
    log(app, "Preparing cloaks...");
    // OptiFine: Forge only.
    if facts["forge"].as_bool() == Some(true) {
        match run_prepare("optifine", json!({ "optifine": facts["optifine"] })) {
            Ok(lines) => {
                lines.iter().for_each(|l| log(app, l));
                // kept on disk too: a failed download left no trace once the launcher was closed
                crate::bsession::launcher_log(&data_dir, "launch.log", &lines);
                if optifine_missing(&lines, Path::new(&instance)) {
                    app.state::<crate::PushQueue>().push(app, json!({ "type": "optifine.missing" }));
                }
            }
            Err(why) => declined!(app, "optifine", why),
        }
    }
    match run_prepare("tidy", json!({})) {
        Ok(lines) => {
            lines.iter().for_each(|l| log(app, l));
            // A player's own jar moved aside reads as "my mod didn't work" unless they are told.
            if let Some(message) = superseded_toast(&lines) {
                app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": message }));
            }
        }
        Err(why) => declined!(app, "tidy", why),
    }
    for line in crate::cloak::launch_step(app, Path::new(&instance)) {
        log(app, &line);
    }
    step_start = log_step(app, "Cloaks ready", step_start, Some("Writing game files..."));

    // Instance exports (menu background, theme, splash, backend config), with the state as it is NOW (the cloak
    // step above may have changed the cosmetics).
    let snapshot = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let export_ask = json!({
        "instance": instance,
        "gold": facts["gold"],
        "baseUrl": facts["baseUrl"],
        "state": { "settings": snapshot["settings"], "cosmetics": snapshot["cosmetics"] },
    });
    match crate::exports::handle_ask(&export_ask) {
        Ok(()) => log(app, "Menu background, theme, splash and backend config written."),
        Err(why) => declined!(app, "exports", why),
    }
    scrub_old_game_tokens(&data_dir);
    crate::accounts::export_roster(app, Path::new(&instance));
    for line in crate::betajar::export_vulkan_beta(app, &snapshot, Path::new(&data_abs), Path::new(&instance), core_ask["profile"]["gameVersion"].as_str().unwrap_or("")) {
        log(app, &line);
    }
    log_step(app, "Game files written", step_start, None);
    match run_prepare("readme", json!({ "profileName": name, "versionId": version_id })) {
        Ok(lines) => lines.iter().for_each(|l| log(app, l)),
        Err(why) => declined!(app, "readme", why),
    }
    crate::bsession::launcher_log(&data_dir, "launch.log", &[format!("Runtime install prepared for {name} on {version_id}.")]);
    crate::slog!("[run] install of {name:?} ({version_id}) done in Rust in {} ms", started.elapsed().as_millis());
    Installed::Done(version_id, facts)
}

/// A game this module started.
pub struct Started {
    pub pid: u32,
    pub profile_id: String,
    pub profile_name: String,
    /// What play.rs tracks the game with (log file, instance, ready-state file...).
    pub adopt: Value,
}

pub enum Launched {
    Started(Started),
    /// Not started (a download failed, the command could not be built). The reason is already in the log.
    Declined,
    Failed(String),
}

/// No Java for this launch: the reason goes to the launcher log, the player gets one line.
fn no_java(why: &str) -> Launched {
    crate::slog!("[run] launch stopped (Java download: {why})");
    Launched::Failed("Could not download Java. Check your internet connection and try again.".into())
}

macro_rules! decline_launch {
    ($why:expr) => {{
        let why: String = $why;
        crate::slog!("[run] launch stopped ({why})");
        return Launched::Declined;
    }};
}

/// The launch after the install above: the Java choice, natives, the command, the launch logs, and the start.
/// The backend sync, the modern options seed, the OptiFine defaults and the session token come from prelaunch.rs.
pub fn launch(app: &AppHandle, version_id: &str, facts: &Value) -> Launched {
    let asked: Result<Value, String> = Ok(crate::prelaunch::answer(app, Path::new(&text(&facts["instance"])), &text(&facts["profileId"])));
    let pre = match asked {
        Ok(p) if p["ok"].as_bool() == Some(true) => p,
        Ok(p) => return Launched::Failed(text(&p["error"])),
        Err(e) => decline_launch!(format!("no prelaunch answer: {e}")),
    };
    if pre["sync"].as_bool() == Some(true) {
        log(app, "Syncing SourClient account services (background)...");
    }
    let state = &pre["state"];
    // By id: two profiles can have the same name, and the other one's version picked the wrong Java (1 Jan 2027).
    let profile_id = text(&facts["profileId"]);
    let Some(saved) = crate::profiles::by_id(state, &profile_id) else {
        decline_launch!(format!("no profile {profile_id:?} in the launch snapshot"));
    };
    let profile_name = crate::profiles::profile_name(saved);
    let data_dir = text(&facts["dataDir"]);
    let game_root = text(&facts["gameRoot"]);
    let instance = std::path::PathBuf::from(text(&facts["instance"]));
    // 1.8.9: Java 21 by default, Java 8 while the profile holds the player's own mods (java189.rs).
    let java_why = crate::java189::why(saved, &instance);
    let profile = crate::java189::with_effective(saved, &instance);
    let merged = match crate::launch::load_merged(&game_root, version_id) {
        Ok(m) => m,
        Err(why) => decline_launch!(why),
    };
    let natives = instance.join("natives");
    let logs = instance.join("logs");
    for dir in [&natives, &logs] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            return Launched::Failed(format!("{}: {e}", dir.display()));
        }
    }
    if let Err(why) = crate::natives::extract_natives(&game_root, &merged.libraries, &natives) {
        return Launched::Failed(why);
    }
    log(app, "Natives extracted.");
    for line in pre["lines"].as_array().into_iter().flatten() {
        log(app, &text(line));
    }

    // Choose a Java, downloading a Temurin through temurin.rs when that is the answer, then choosing again.
    let home = crate::install::home();
    let bundle = Path::new(&text(&facts["bundledRoot"])).join("sour-forge-1.8.9").join("modern-java");
    let inputs = crate::javasel::Inputs {
        profile: &profile,
        settings: &state["settings"],
        data_dir: &data_dir,
        main_class: &merged.main_class,
        json_java_major: merged.java_major,
        modern_bundle: &bundle,
        home: &home,
    };
    let mut probe = crate::javasel::Probe::default();
    let mut downloaded = false;
    let (java_exec, modern_189) = loop {
        let mut lines = Vec::new();
        let choice = crate::javasel::choose_logged(&inputs, &mut probe, &mut lines);
        lines.iter().for_each(|l| log(app, l));
        match choice {
            Ok(crate::javasel::Choice::Java { exec, modern_189 }) => break (exec, modern_189),
            Ok(crate::javasel::Choice::NeedsDownload(major)) if !downloaded => {
                downloaded = true;
                let mut live = |line: String| log(app, &line);
                match crate::temurin::handle_ask(&json!({ "major": major, "dataDir": data_dir }), &mut live) {
                    Ok(answer) if answer["java"].is_string() => probe = crate::javasel::Probe::default(),
                    Ok(answer) => return no_java(&format!("Java {major}: {}", text(&answer["error"]))),
                    Err(why) => return no_java(&why),
                }
            }
            Ok(crate::javasel::Choice::NeedsDownload(major)) => decline_launch!(format!("Java {major} still missing after its download")),
            Err(why) => decline_launch!(why),
        }
    };

    let secret = text(&pre["token"]);
    let (ram, threads) = (crate::launch::total_ram_mb(), crate::launch::threads());
    let build = |secret: &str| {
        crate::launch::build(&crate::launch::Inputs {
            state,
            profile: saved,
            version_id,
            java_exec: &java_exec,
            home: &home,
            data_dir: None,
            token: secret,
            total_ram_mb: ram,
            threads,
            modern_189: modern_189.as_ref().map(|(b, s)| (b.as_str(), s.as_str())),
        })
    };
    let command = match build(&secret) {
        Ok(c) => c,
        Err(why) => decline_launch!(why),
    };
    let masked = match build(if secret.is_empty() { "" } else { "<token>" }) {
        Ok(c) => c,
        Err(why) => decline_launch!(why),
    };

    // Linux: the AppImage's own tools (xrandr) copied beside the data, for the game's PATH (linuxtools.rs).
    let tools_bin = crate::linuxtools::ensure(Path::new(&data_dir));
    #[cfg(not(windows))]
    if let Some(why) = lwjgl2_missing_xrandr(&command, tools_bin.as_deref()) {
        return Launched::Failed(why);
    }

    log(app, "Launching Minecraft...");
    log(app, &format!("Using Java runtime: {java_exec}"));
    // The first ten args - never the token, which sits far past them; masked to be sure.
    let head: Vec<&str> = masked.iter().take(10).map(String::as_str).collect();
    log(app, &format!("{}{}", head.join(" "), if masked.len() > 10 { " ..." } else { "" }));
    crate::bsession::launcher_log(&data_dir, "launch.log", &[format!("Launching {profile_name} with Java {java_exec}.")]);

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    prune_launch_logs(&logs);
    let log_file = logs.join(format!("launcher-{stamp}.log"));
    let ready_state = instance.join("sourclient").join("runtime-status.properties");
    let _ = std::fs::remove_file(&ready_state);
    let session_log = create_session_log(&data_dir, &stamp, &profile_name, version_id, &instance, &log_file, &java_exec, &command);
    log(app, &format!("Launcher log: {}", log_file.display()));
    if let Some(session) = &session_log {
        log(app, &format!("Launch session: {}", session.display()));
    }

    // First line of the game log: players send that file, not launch.log.
    let first_line = java_why.map(|w| format!("[SourLauncher] 1.8.9 asked for {w}; running {java_exec}
")).unwrap_or_default();
    let (pid, mut child) = match start(&command, &instance, &log_file, tools_bin.as_deref(), &first_line) {
        Ok(started) => started,
        Err(why) => return Launched::Failed(why),
    };
    crate::slog!("[run] {profile_name:?}: started pid {pid} ({} args, Java {java_exec})", command.len());
    crate::bsession::launcher_log(&data_dir, "launch.log", &[format!(
        "[{stamp}] Process started for {profile_name} with PID {pid}."
    )]);
    if let Some(session) = &session_log {
        append_session_log(session, &format!("Process started with PID {pid}."));
    }
    // The exit code is logged by the one holding the child; watch.rs follows the pid for the rest.
    let started_at = std::time::SystemTime::now();
    let (combine_instance, combine_log) = (instance.clone(), log_file.clone());
    std::thread::Builder::new()
        .name("sour-run-exit".into())
        .spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            crate::slog!("[run] game pid {pid} exited with {code}");
            crate::gamelog::combine(&combine_instance, &combine_log, started_at, code);
            #[cfg(not(windows))]
            crate::unixproc::record_exit(pid, code);
        })
        .ok();
    let adopt = json!({
        "logFile": log_file.display().to_string(),
        "sessionLog": session_log.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
        "readyStateFile": ready_state.display().to_string(),
        "instance": instance.display().to_string(),
        "stamp": stamp,
        "javaExec": java_exec,
        "command": masked,
        "modern189": modern_189.is_some(),
    });
    Launched::Started(Started { pid, profile_id, profile_name, adopt })
}

/// Once per launcher run, before the first launch writes its roster: blank the plain-text tokens that games and
/// launchers from before gamekey.rs left in every profile's sourclient/*.json (gamekey::scrub_plaintext).
fn scrub_old_game_tokens(data_dir: &str) {
    static DONE: std::sync::Once = std::sync::Once::new();
    if data_dir.trim().is_empty() {
        return;
    }
    DONE.call_once(|| {
        let n = crate::gamekey::scrub_plaintext(&Path::new(data_dir).join("instances"));
        if n > 0 {
            crate::slog!("[gamekey] blanked plain-text tokens in {n} old game file(s)");
        }
    });
}

/// Start the game with stdout+stderr into the launch log and no console window (spawn.rs's `spawn_game`).
fn start(command: &[String], instance: &Path, log_file: &Path, tools_bin: Option<&Path>, first_line: &str) -> Result<(u32, std::process::Child), String> {
    let (program, args) = command.split_first().ok_or("empty command")?;
    let mut out = std::fs::File::create(log_file).map_err(|e| format!("launch log: {e}"))?;
    let _ = std::io::Write::write_all(&mut out, first_line.as_bytes());
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut process = std::process::Command::new(program);
    process.args(args).current_dir(instance).stdin(std::process::Stdio::null()).stdout(out).stderr(err);
    if let Some(bin) = tools_bin {
        process.env("PATH", crate::linuxtools::game_path(bin));
    }
    // The key the token fields of its sourclient/*.json files are sealed with (gamekey.rs). The environment, so it
    // is never on the command line (which other programs and the launch log can read) nor in the profile folder.
    if let Some(key) = crate::gamekey::key_text() {
        process.env(crate::gamekey::ENV, key);
    }
    if let Some((name, value)) = mesa_glthread_env(cfg!(target_os = "linux"), std::env::var_os(MESA_GLTHREAD).is_some()) {
        process.env(name, value);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x0800_0000);
    }
    let child = process.spawn().map_err(|e| format!("could not start {program}: {e}"))?;
    Ok((child.id(), child))
}

const MESA_GLTHREAD: &str = "mesa_glthread";

/// Mesa's GL threading (more fps on Linux with an AMD or Intel GPU).
/// Mesa turns it on per application from its driconf list, and its Minecraft entry (Nov 2021, "+30%")
/// matches the official launcher, not a `java` started by us, so our games ran with it off. Linux only; NVIDIA's
/// driver ignores the variable. A value the user already set (`mesa_glthread=false` to opt out) is left alone.
fn mesa_glthread_env(linux: bool, user_set: bool) -> Option<(&'static str, &'static str)> {
    (linux && !user_set).then_some((MESA_GLTHREAD, "true"))
}

/// LWJGL 2 (1.8.9, 1.12.2) on Linux reads the screen modes by RUNNING `xrandr`; without it the list is empty and
/// the game dies at start-up on `ArrayIndexOutOfBoundsException: 0` in `LinuxDisplay.getAvailableDisplayModes`
/// (seen in WSL). The AppImage carries its own copy (linuxtools.rs, `tools_bin`), so this only fires for a
/// dev or distro-packaged run on a system without one.
#[cfg(not(windows))]
fn lwjgl2_missing_xrandr(command: &[String], tools_bin: Option<&Path>) -> Option<String> {
    let lwjgl2 = command.iter().any(|a| a.contains("/org/lwjgl/lwjgl/lwjgl/2."));
    // An X11 tool: a Mac's LWJGL 2 asks Cocoa for the screen modes, never xrandr.
    if cfg!(target_os = "macos") || !lwjgl2 || on_path("xrandr") || tools_bin.is_some_and(|b| b.join("xrandr").is_file()) {
        return None;
    }
    Some(
        "This Minecraft version needs the xrandr program, which is not installed. Install it and press Play again:\n\n\
         Ubuntu, Debian, Mint: sudo apt install x11-xserver-utils\n\
         Fedora: sudo dnf install xrandr\n\
         Arch, SteamOS: sudo pacman -S xorg-xrandr"
            .into(),
    )
}

#[cfg(not(windows))]
fn on_path(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            std::fs::metadata(dir.join(program)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

#[cfg(all(test, not(windows)))]
mod xrandr_tests {
    #[test]
    fn only_lwjgl2_needs_xrandr() {
        let modern = vec!["java".to_string(), "-cp".into(), "/x/libraries/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar".into()];
        assert_eq!(super::lwjgl2_missing_xrandr(&modern, None), None);
        // An LWJGL 2 launch with the bundled copy in tools_bin needs nothing installed.
        let dir = std::env::temp_dir().join(format!("sour-xrandr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("xrandr"), b"#!/bin/sh\n").unwrap();
        let old = vec!["java".to_string(), "/x/libraries/org/lwjgl/lwjgl/lwjgl/2.9.4/lwjgl-2.9.4.jar".into()];
        assert_eq!(super::lwjgl2_missing_xrandr(&old, Some(&dir)), None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(super::on_path("sh"));
        assert!(!super::on_path("definitely-not-a-program-sc"));
    }
}

/// Keep the newest 60 `launcher-*.log`; a locked one is skipped.
fn prune_launch_logs(logs: &Path) {
    let Ok(entries) = std::fs::read_dir(logs) else { return };
    let mut found: Vec<(std::time::SystemTime, std::path::PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("launcher-") && n.ends_with(".log")
        })
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in found.into_iter().skip(60) {
        let _ = std::fs::remove_file(path);
    }
}

const SECRET_FLAG: &str = concat!("--access", "Token");

/// The session value after the flag (or in `flag=value`) replaced.
pub fn redact(command: &[String]) -> String {
    let joined = format!("{SECRET_FLAG}=");
    let mut out = Vec::with_capacity(command.len());
    let mut next = false;
    for arg in command {
        if next {
            out.push("<redacted>".to_string());
            next = false;
        } else if arg == SECRET_FLAG {
            out.push(arg.clone());
            next = true;
        } else if arg.starts_with(&joined) {
            out.push(format!("{joined}<redacted>"));
        } else {
            out.push(arg.clone());
        }
    }
    out.join(" ")
}

/// A safe id for the session file name: letters, digits, `._-`, other runs as one `-`, lower case.
fn safe_id(value: &str) -> String {
    if value.trim().is_empty() {
        return "report".into();
    }
    let mut out = String::new();
    let mut run = false;
    for c in value.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            run = false;
        } else if !run {
            out.push('-');
            run = true;
        }
    }
    out.to_lowercase()
}

/// The launch session log: `<dataDir>/logs/launches/launch-<id>.log`, the command redacted.
#[allow(clippy::too_many_arguments)]
fn create_session_log(data_dir: &str, id: &str, profile: &str, version: &str, instance: &Path, output: &Path, java: &str, command: &[String]) -> Option<std::path::PathBuf> {
    if data_dir.trim().is_empty() {
        return None;
    }
    let dir = Path::new(data_dir).join("logs").join("launches");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("launch-{}.log", safe_id(id)));
    let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let lines = [
        "Sour Client launch session".to_string(),
        format!("Launch ID: {id}"),
        format!("Time: {time}"),
        format!("Profile: {profile}"),
        format!("Version: {version}"),
        format!("Instance: {}", instance.display()),
        format!("Launch output log: {}", output.display()),
        format!("Java: {java}"),
        format!("Command: {}", redact(command)),
    ];
    let mut body = String::new();
    for line in lines {
        body.push_str(&line);
        body.push_str("\r\n");
    }
    std::fs::write(&file, body).ok()?;
    Some(file)
}

fn append_session_log(file: &Path, message: &str) {
    use std::io::Write;
    let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(format!("[{time}] {message}\r\n").as_bytes());
    }
}

/// The OptiFine download failed and the profile has no OptiFine jar from an earlier launch.
fn optifine_missing(lines: &[String], instance: &Path) -> bool {
    let has_jar = |dir: &Path| {
        std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.contains("optifine") && name.ends_with(".jar")
        })
    };
    let mods = instance.join("mods");
    lines.iter().any(|l| l.ends_with("Launch continues without it.")) && !has_jar(&mods) && !has_jar(&mods.join("1.8.9"))
}

/// The toast for jars `prepare::quarantine_superseded` moved this launch (its "Superseded external mod" lines).
fn superseded_toast(lines: &[String]) -> Option<String> {
    let moved: Vec<(&str, &str)> = lines
        .iter()
        .filter(|l| l.starts_with("Superseded external mod"))
        .filter_map(|l| {
            let rest = &l[l.find("moved ")? + 6..];
            let name = &rest[..rest.find(" -> ")?];
            let reason = rest.find(" — ").map(|i| rest[i + " — ".len()..].trim()).unwrap_or("");
            Some((name, reason))
        })
        .collect();
    match moved.as_slice() {
        [] => None,
        [(name, reason)] => Some(format!("Moved {name} out of your mods: Sour Client has this built in. {reason}").trim().to_string()),
        many => Some(format!(
            "Moved {} mods out of your mods folder because Sour Client has them built in: {}. They are in sourclient/superseded-mods.",
            many.len(),
            many.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mesa_glthread_only_on_linux_and_never_over_the_user() {
        assert_eq!(super::mesa_glthread_env(true, false), Some(("mesa_glthread", "true")));
        assert_eq!(super::mesa_glthread_env(true, true), None);
        assert_eq!(super::mesa_glthread_env(false, false), None);
    }

    #[test]
    fn superseded_jars_get_a_toast() {
        let one = vec![
            "Preparing cloaks...".to_string(),
            "Superseded external mod (Sour Client module 'camera'): moved Zoomer-1.0.jar -> sourclient/superseded-mods/Zoomer-1.0.jar — Use Mods → Camera → Zoom.".to_string(),
        ];
        assert_eq!(super::superseded_toast(&one).unwrap(), "Moved Zoomer-1.0.jar out of your mods: Sour Client has this built in. Use Mods → Camera → Zoom.");
        let mut two = one.clone();
        two.push("Superseded external mod (Sour Client module 'fullbright'): moved fb.jar -> sourclient/superseded-mods/fb.jar — Use Mods → Fullbright.".to_string());
        assert!(super::superseded_toast(&two).unwrap().starts_with("Moved 2 mods out of your mods folder"));
        assert!(super::superseded_toast(&["nothing".to_string()]).is_none());
    }

    #[test]
    fn optifine_missing_only_when_no_jar_is_there() {
        let dir = std::env::temp_dir().join(format!("sour-ofmissing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let failed = vec!["OptiFine download failed: offline Launch continues without it.".to_string()];
        assert!(super::optifine_missing(&failed, &dir), "no mods folder yet");
        assert!(!super::optifine_missing(&["OptiFine x.jar ready.".to_string()], &dir));
        // offline, with the jar from an earlier launch: the game has OptiFine
        std::fs::create_dir_all(dir.join("mods/1.8.9")).unwrap();
        std::fs::write(dir.join("mods/1.8.9/OptiFine_1.8.9_HD_U_M5.jar"), b"x").unwrap();
        assert!(!super::optifine_missing(&failed, &dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repair_empties_natives_but_never_through_a_link() {
        let dir = std::env::temp_dir().join(format!("sour-natives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let natives = dir.join("natives");
        super::clear_dir_content(&natives).unwrap();
        assert!(natives.is_dir(), "made when missing");
        std::fs::create_dir_all(natives.join("sub")).unwrap();
        std::fs::write(natives.join("lwjgl.dll"), b"x").unwrap();
        std::fs::write(natives.join("sub/a.dll"), b"x").unwrap();
        super::clear_dir_content(&natives).unwrap();
        assert_eq!(std::fs::read_dir(&natives).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn the_session_value_never_reaches_the_session_log() {
        let joined = format!("{SECRET_FLAG}=X");
        let cmd: Vec<String> = vec!["java".into(), SECRET_FLAG.into(), "SECRET".into(), "--uuid".into(), "u".into(), joined];
        assert_eq!(redact(&cmd), format!("java {SECRET_FLAG} <redacted> --uuid u {SECRET_FLAG}=<redacted>"));
    }

    #[test]
    fn session_ids_follow_java() {
        assert_eq!(safe_id("20261111-093448"), "20261111-093448");
        assert_eq!(safe_id("A b//c"), "a-b-c");
        assert_eq!(safe_id(" "), "report");
    }
}
