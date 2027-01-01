//! The Play button: `launch.start / cancel / state`.
//!
//! The shell owns the checklist and its pushes, the "one launch at a time" rule, the second-game table,
//! the roster of running games, cancel / stop (it kills the process itself), the wait for each game to end,
//! the launch action (minimize / tray / close) and the Discord game count. The steps of a launch (session,
//! install, launch, track) are in launchsession.rs, run.rs and watch.rs.
//!
//! Push bodies keep a fixed key order: the body first, `type` last.

use serde_json::{json, Value};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_PLAY").as_deref() == Ok("1") && std::env::var("SOUR_RUST_SPAWN").as_deref() == Ok("1")
}

// ---- processes --------------------------------------------------------------------------------------

/// A game process by handle, opened the moment its pid is known so the pid can never be reused under us.
struct Proc {
    pid: u32,
    #[cfg(windows)]
    handle: isize,
}

#[cfg(windows)]
impl Proc {
    fn open(pid: u32) -> Option<Proc> {
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
        let access = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        let handle = unsafe { OpenProcess(access, false, pid) }.ok()?;
        Some(Proc { pid, handle: handle.0 as isize })
    }

    fn h(&self) -> windows::Win32::Foundation::HANDLE {
        windows::Win32::Foundation::HANDLE(self.handle as *mut core::ffi::c_void)
    }

    /// True once the process has ended (or `millis` passed: false).
    fn wait(&self, millis: u32) -> bool {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.h(), millis) == WAIT_OBJECT_0 }
    }

    fn alive(&self) -> bool {
        !self.wait(0)
    }

    /// The exit code once it has ended; -1 when it cannot be read.
    fn exit_code(&self) -> i32 {
        let mut code = 0u32;
        match unsafe { windows::Win32::System::Threading::GetExitCodeProcess(self.h(), &mut code) } {
            Ok(()) => code as i32,
            Err(_) => -1,
        }
    }

    /// TerminateProcess (exit code 1) - on this process AND everything under it. A `javapath` / `java8path`
    /// java.exe (Oracle's stub, which the Java choice can land on) is a parent that waits on the real JVM:
    /// killing only the direct child leaves the game window up while the launcher says "Ready to launch".
    /// Descendants are listed first, then killed root-last so none can be re-parented out of reach mid-way.
    fn kill(&self) {
        use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
        for pid in descendants(self.pid) {
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                    let _ = TerminateProcess(h, 1);
                    let _ = windows::Win32::Foundation::CloseHandle(h);
                }
            }
        }
        unsafe {
            let _ = TerminateProcess(self.h(), 1);
        }
    }
}

/// Every process below `root`, deepest first (a ToolHelp snapshot of parent ids).
#[cfg(windows)]
fn descendants(root: u32) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut pairs = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    tree_below(root, &pairs)
}

/// The pids under `root` in `(pid, parent)` pairs, deepest first. Pure, so the order is tested.
pub fn tree_below(root: u32, pairs: &[(u32, u32)]) -> Vec<u32> {
    let mut levels: Vec<Vec<u32>> = vec![vec![root]];
    let mut seen = std::collections::HashSet::from([root]);
    loop {
        let next: Vec<u32> = pairs
            .iter()
            .filter(|(pid, parent)| levels.last().unwrap().contains(parent) && *pid != 0 && seen.insert(*pid))
            .map(|(pid, _)| *pid)
            .collect();
        if next.is_empty() {
            break;
        }
        levels.push(next);
    }
    levels.into_iter().skip(1).rev().flatten().collect()
}

#[cfg(windows)]
impl Drop for Proc {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.h());
        }
    }
}

/// Off Windows: /proc (`unixproc`). No handle pins the pid, so `open` only checks it is running now.
#[cfg(not(windows))]
impl Proc {
    fn open(pid: u32) -> Option<Proc> {
        crate::unixproc::alive(pid).then_some(Proc { pid })
    }
    fn wait(&self, millis: u32) -> bool {
        crate::unixproc::wait(self.pid, millis)
    }
    fn alive(&self) -> bool {
        crate::unixproc::alive(self.pid)
    }
    /// The whole tree, deepest first then the root, as on Windows (a wrapper script must not outlive its JVM).
    fn kill(&self) {
        for pid in tree_below(self.pid, &crate::unixproc::pairs()) {
            crate::unixproc::kill(pid);
        }
        crate::unixproc::kill(self.pid);
    }

    /// From the reaper thread in run.rs, which owns the child (only a parent can read it on Linux).
    fn exit_code(&self) -> i32 {
        crate::unixproc::exit_code(self.pid, Duration::from_secs(2)).unwrap_or(-1)
    }
}

struct Game {
    proc: Proc,
    profile_id: String,
    profile: String,
    instance: String,
    /// A 1.8.9 launch on Java 21: the marker the mod writes on reaching a menu.
    modern_ready: Option<std::path::PathBuf>,
}

/// Whether a process is still running (gamelog.rs shows "the game has closed" from it).
pub fn pid_alive(pid: u32) -> bool {
    Proc::open(pid).map(|p| p.alive()).unwrap_or(false)
}

pub fn live_game(app: &AppHandle) -> Option<(String, String)> {
    let newest = with(|c| c.games.iter().rev().find(|g| g.proc.alive()).cloned())?;
    let state = hub_state(app);
    let version = crate::profiles::by_id(&state, &newest.profile_id)
        .map(|p| crate::launch::jstr(&p["gameVersion"]))
        .unwrap_or_default();
    Some((version, newest.instance.clone()))
}

/// A game is still running out of `folder`, also one from before this launcher was restarted, or is being launched there.
/// Ask this before moving or deleting a profile's folder: only Windows refuses that by itself while the game is open.
pub fn instance_in_use(folder: &std::path::Path) -> bool {
    // Windows paths are case-blind; Linux ones are not.
    #[cfg(windows)]
    let norm = |p: &str| p.to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    #[cfg(not(windows))]
    let norm = |p: &str| crate::launch::jpath(p);
    let want = norm(&folder.to_string_lossy());
    let same = |g: &Game| norm(&g.instance) == want;
    let preparing = |c: &Ctl| c.running && folder.file_name().is_some_and(|f| norm(&f.to_string_lossy()) == norm(&crate::launch::safe(&c.preparing)));
    with(|c| preparing(c) || c.games.iter().any(|g| g.proc.alive() && same(g)) || c.launching.as_ref().map_or(false, |g| same(g)))
        || crate::watch::marked_running(folder, &|i| norm(i) == want)
}

// ---- controller state ---------------------------------------------------------------------------------

#[derive(Default)]
struct Ctl {
    running: bool,
    /// The profile the running launch is for.
    preparing: String,
    /// Bumped by every start, so a launch still unwinding after a cancel cannot clear the NEXT one's flags.
    generation: u64,
    cancel_requested: bool,
    cancelled_at: Option<Instant>,
    /// "Cancelling" on the button, cleared where the launch (or the stopped game) has really unwound.
    cancelling: bool,
    /// The game the in-flight launch just started, until it joins `games` (a cancel kills only this one).
    launching: Option<Arc<Game>>,
    games: Vec<Arc<Game>>,
}

static CTL: Mutex<Option<Ctl>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> R {
    let mut guard = CTL.lock().unwrap();
    f(guard.get_or_insert_with(Ctl::default))
}

fn alive_count(ctl: &Ctl) -> usize {
    ctl.games.iter().filter(|g| g.proc.alive()).count()
}

/// Whether any game is running (`shell.rs` request_close asks this).
pub fn game_alive() -> bool {
    with(|c| alive_count(c) > 0)
}

// ---- pure rules (unit-tested) ---------------------------------------------------------------------------

/// Why a second game may not start, the whole table; None = it may.
pub fn second_launch_refusal(game_alive: bool, multi_allowed: bool, gold: bool, clashing_profile: Option<&str>) -> Option<String> {
    if !game_alive {
        return None;
    }
    if !multi_allowed {
        return Some(if gold {
            "Minecraft is already running. Turn on “Run more than one game” in Settings to open a second one.".into()
        } else {
            "Minecraft is already running. Close it first, or get Sour Gold to play several games at once.".into()
        });
    }
    clashing_profile.map(|name| {
        format!("“{name}” is already running. Duplicate the profile to run it twice.")
    })
}

/// The active profile: the active id, else the first.
fn active_profile<'a>(profiles: &'a Value, active: &str) -> Option<&'a Value> {
    let list = profiles.as_array()?;
    list.iter().find(|p| p["id"].as_str() == Some(active)).or_else(|| list.first())
}

/// Why Play is not ready, over the state.json document.
pub fn not_ready_reason(state: &Value) -> Option<&'static str> {
    let active = state["activeAccountId"].as_str().unwrap_or("");
    let account = crate::accounts::active_account(&state["accounts"], active);
    let usable = account.is_some_and(|a| {
        !a["uuid"].as_str().unwrap_or("").trim().is_empty() && !a["type"].as_str().unwrap_or("").eq_ignore_ascii_case("Local")
    });
    if !usable {
        return Some("Sign in with a Microsoft account before launching.");
    }
    if active_profile(&state["profiles"], state["activeProfileId"].as_str().unwrap_or("")).is_none() {
        return Some("No profile selected.");
    }
    None
}

/// The launch action setting as the window closer uses it; None = keep open.
pub fn launch_mode(settings: &Value) -> Option<&'static str> {
    let raw = settings["launchAction"].as_str().map(|s| s.trim().to_lowercase());
    let action = match raw.as_deref() {
        Some(a @ ("keep_open" | "minimize" | "tray" | "close")) => a.to_string(),
        _ if settings["keepLauncherOpen"].as_bool().unwrap_or(false) => "keep_open".into(),
        _ => "minimize".into(),
    };
    match action.as_str() {
        "keep_open" => None,
        "close" => Some("close"),
        "tray" => Some("tray"),
        _ => Some("minimize"),
    }
}

fn payload(kind: &str, mut body: serde_json::Map<String, Value>) -> Value {
    body.insert("type".into(), json!(kind));
    Value::Object(body)
}

/// A progress push: fraction < 0 sends no progress figure.
pub fn progress_body(fraction: f64, status: Option<&str>, busy: bool) -> Value {
    let mut body = serde_json::Map::new();
    if fraction >= 0.0 {
        body.insert("progress".into(), json!(fraction));
    }
    if let Some(status) = status {
        body.insert("status".into(), json!(status));
    }
    body.insert("busy".into(), json!(busy));
    payload("launch.progress", body)
}

fn stage_body(id: &str, status: &str) -> Value {
    let mut body = serde_json::Map::new();
    body.insert("stage".into(), json!(id));
    body.insert("status".into(), json!(status));
    body.insert("busy".into(), json!(true));
    payload("launch.progress", body)
}

fn error_body(detail: &str) -> Value {
    let mut body = serde_json::Map::new();
    body.insert("status".into(), json!(detail));
    body.insert("error".into(), json!(true));
    body.insert("busy".into(), json!(false));
    payload("launch.progress", body)
}

pub fn plan_body() -> Value {
    let step = |id: &str, label: &str| json!({ "id": id, "label": label });
    let mut body = serde_json::Map::new();
    body.insert(
        "steps".into(),
        json!([step("session", "Checking your session"), step("assets", "Downloading assets"), step("start", "Starting Minecraft")]),
    );
    payload("launch.plan", body)
}

// ---- talking to the page --------------------------------------------------------------------------------

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn emit(app: &AppHandle, fraction: f64, status: Option<&str>, busy: bool) {
    push(app, progress_body(fraction, status, busy));
}

/// One progress line: no fraction, busy.
pub fn emit_line(app: &AppHandle, line: &str) {
    emit(app, -1.0, Some(line), true);
}

fn hub_state(app: &AppHandle) -> Value {
    app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null)
}

/// The active account's cached plan (meinfo.rs). Unanswered = no Gold: a paid perk
/// fails CLOSED.
async fn gold(app: &AppHandle) -> bool {
    crate::meinfo::theme_gold(app)
}

fn multi_allowed(state: &Value, gold: bool) -> bool {
    state["settings"]["allowMultipleInstances"].as_bool().unwrap_or(false) && gold
}

/// The three liveness facts every `launch.done` carries.
fn live_state(app: &AppHandle) -> Value {
    let gold = tauri::async_runtime::block_on(gold(app));
    let state = hub_state(app);
    let count = with(|c| alive_count(c));
    let mut body = serde_json::Map::new();
    body.insert("gameAlive".into(), json!(count > 0));
    body.insert("gameCount".into(), json!(count));
    body.insert("canLaunchAnother".into(), json!(multi_allowed(&state, gold)));
    body.insert("games".into(), json!(with(|c| alive_profiles(c))));
    payload("launch.done", body)
}

/// The profile names of every game still running, oldest first (the page marks each card from it).
fn alive_profiles(c: &Ctl) -> Vec<String> {
    c.games.iter().filter(|g| g.proc.alive()).map(|g| g.profile.clone()).collect()
}

/// Stop one running game by its profile name; the others keep going. Its watcher sends `launch.done` when it ends.
fn stop_game(profile: &str) {
    let targets: Vec<Arc<Game>> = with(|c| c.games.iter().filter(|g| g.profile == profile && g.proc.alive()).cloned().collect());
    for game in targets {
        std::thread::spawn(move || {
            game.proc.kill();
            game.proc.wait(30_000);
        });
    }
}

/// How a job (or the launch) ended when it did not succeed.
enum Stop {
    Cancelled,
    Failed(String),
}

// ---- the routes -----------------------------------------------------------------------------------------

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !enabled() {
        return None;
    }
    let answer = match action {
        "launch.start" => {
            let server = request["server"].as_str().map(str::to_string);
            let refusal = start(app, server).await;
            let mut out = json!({ "ok": true, "started": refusal.is_none() });
            if let Some(reason) = refusal {
                out["error"] = json!(reason);
            }
            out
        }
        // A friend's Join while that profile's game is already open: hand the running game the server (the mod's
        // SourJoinServer picks it up within a second and connects).
        "launch.joinRunning" => {
            let profile = request["profile"].as_str().unwrap_or("").to_string();
            let server = request["server"].as_str().unwrap_or("").to_string();
            let instance = with(|c| {
                c.games.iter().rev().find(|g| (profile.is_empty() || g.profile == profile) && g.proc.alive())
                    .map(|g| g.instance.clone())
            });
            match instance {
                None => json!({ "ok": true, "joined": false, "error": "That game isn’t running." }),
                Some(dir) => match crate::launch::write_join_request(&dir, &server) {
                    Ok(()) => json!({ "ok": true, "joined": true }),
                    Err(e) => json!({ "ok": true, "joined": false, "error": e }),
                },
            }
        }
        "launch.cancel" => {
            // {profile}: stop that one game only (two running at once); none = the launch, else every game.
            match request["profile"].as_str().filter(|p| !p.is_empty()) {
                Some(name) => stop_game(name),
                None => cancel(app),
            }
            json!({ "ok": true })
        }
        "launch.state" => {
            let gold = gold(app).await;
            let state = hub_state(app);
            let (running, count, cancelling) = with(|c| (c.running, alive_count(c), c.cancelling));
            let reason = not_ready_reason(&state);
            json!({
                "ok": true,
                "running": running,
                "gameAlive": count > 0,
                "gameCount": count,
                "canLaunchAnother": multi_allowed(&state, gold),
                "games": with(|c| alive_profiles(c)),
                "cancelling": cancelling,
                "ready": reason.is_none(),
                "readyReason": reason,
            })
        }
        _ => return None,
    };
    Some(Ok(answer.to_string()))
}

/// None when the launch started, otherwise why not.
async fn start(app: &AppHandle, server: Option<String>) -> Option<String> {
    let gold = gold(app).await;
    let state = hub_state(app);
    let generation = {
        let mut guard = CTL.lock().unwrap();
        let ctl = guard.get_or_insert_with(Ctl::default);
        if ctl.running {
            return Some("A launch is already running.".into());
        }
        if let Some(reason) = not_ready_reason(&state) {
            return Some(reason.into());
        }
        let wanted = active_profile(&state["profiles"], state["activeProfileId"].as_str().unwrap_or(""))
            .and_then(|p| p["name"].as_str())
            .unwrap_or("");
        let clash = ctl.games.iter().find(|g| g.profile == wanted && g.proc.alive()).map(|g| g.profile.clone());
        if let Some(refusal) = second_launch_refusal(alive_count(ctl) > 0, multi_allowed(&state, gold), gold, clash.as_deref()) {
            return Some(refusal);
        }
        ctl.cancel_requested = false;
        ctl.cancelled_at = None;
        ctl.cancelling = false;
        ctl.running = true;
        ctl.preparing = wanted.to_string();
        ctl.generation += 1;
        ctl.generation
    };
    crate::launch::set_join_server(server);
    push(app, plan_body());
    emit(app, 0.0, Some("Preparing…"), true);
    crate::slog!("[play] launch {generation} started");
    let app = app.clone();
    std::thread::Builder::new()
        .name("sour-play".into())
        .spawn(move || {
            let outcome = run(&app);
            match &outcome {
                Ok(()) => {}
                Err(Stop::Cancelled) => emit(&app, 0.0, Some("Launch cancelled"), false),
                // A cancel interrupts the launch job, and whatever it was blocked in returns its own error -
                // still the cancel the person asked for.
                Err(Stop::Failed(_)) if with(|c| c.cancel_requested) => emit(&app, 0.0, Some("Launch cancelled"), false),
                Err(Stop::Failed(detail)) => {
                    crate::slog!("[play] launch {generation} failed: {detail}");
                    push(&app, error_body(detail));
                }
            }
            with(|c| {
                if c.generation == generation {
                    c.running = false;
                    c.launching = None;
                    c.cancelling = false;
                }
            });
            crate::launch::set_join_server(None);
            push(&app, live_state(&app));
        })
        .ok();
    None
}

fn abort_if_cancelled() -> Result<(), Stop> {
    if with(|c| c.cancel_requested) {
        Err(Stop::Cancelled)
    } else {
        Ok(())
    }
}

/// The optional repair, then the install pass (run.rs): the version and its facts, which the launch job primes
/// itself from.
fn install(app: &AppHandle) -> Result<(String, Value), Stop> {
    let settings = hub_state(app)["settings"].clone();
    let once = settings["repairNextLaunch"].as_bool() == Some(true);
    let repair = once || settings["autoRepairOnLaunch"].as_bool() == Some(true);
    abort_if_cancelled()?;
    match crate::run::install(app, repair) {
        crate::run::Installed::Done(version, facts) => {
            // Settings > Game > Repair game files asks for ONE repair: done, so the next launch is a normal one.
            if once {
                let clear = vec![(vec!["settings".to_string(), "repairNextLaunch".to_string()], Value::from(false))];
                if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, clear)) {
                    crate::slog!("[play] could not clear the one-off repair: {e}");
                }
            }
            Ok((version, facts))
        }
        crate::run::Installed::Failed(why) => Err(Stop::Failed(why)),
        crate::run::Installed::Declined => {
            abort_if_cancelled()?;
            // The step's own reason is already in the launch log.
            Err(Stop::Failed("Couldn’t prepare the game files. Check the launch log for details.".into()))
        }
    }
}

/// The launch, step by step.
fn run(app: &AppHandle) -> Result<(), Stop> {
    crate::log::mark();
    abort_if_cancelled()?;
    push(app, stage_body("session", "Checking your session…"));
    crate::launchsession::run(app, &|line| emit_line(app, line)).map_err(Stop::Failed)?;

    abort_if_cancelled()?;
    push(app, stage_body("assets", "Downloading assets…"));
    let (version, facts) = install(app)?;

    abort_if_cancelled()?;
    push(app, stage_body("start", "Starting Minecraft…"));
    let s = match crate::run::launch(app, &version, &facts) {
        crate::run::Launched::Started(s) => s,
        crate::run::Launched::Failed(why) => return Err(Stop::Failed(why)),
        crate::run::Launched::Declined => {
            return Err(Stop::Failed("Couldn’t start Minecraft. Check the launch log for details.".into()));
        }
    };
    let instance = crate::launch::jstr(&s.adopt["instance"]);
    let game_log = crate::launch::jstr(&s.adopt["logFile"]);
    let modern_ready = (s.adopt["modern189"] == true).then(|| std::path::PathBuf::from(crate::launch::jstr(&s.adopt["readyStateFile"])));
    let (pid, profile_id, profile) = (s.pid, s.profile_id, s.profile_name);
    // Adopted at once, so a cancel arriving now can find it and kill it instead of leaking a running game.
    let proc = Proc::open(pid).ok_or_else(|| Stop::Failed(format!("Minecraft (PID {pid}) ended before it could be watched.")))?;
    let game = Arc::new(Game { proc, profile_id, profile, instance: instance.clone(), modern_ready });
    let cancelled = with(|c| {
        c.launching = Some(game.clone());
        c.cancel_requested
    });
    if cancelled {
        game.proc.kill();
        return Err(Stop::Cancelled);
    }
    // The track job before the roster: it is what will say the playtime row is written.
    let track = rust_track(app, pid, &game.profile_id, &game.profile, &instance);
    with(|c| {
        c.games.push(game.clone());
        c.launching = None;
    });
    if crate::discord::owned() {
        crate::discord::game_started();
    }
    if crate::ingame::enabled() && !instance.is_empty() {
        // The launch account is the active one (the session job ran for it); ingame.rs follows an in-game switch.
        let launch_id = crate::launch::jstr(&hub_state(app)["activeAccountId"]);
        let watched = game.clone();
        crate::ingame::start(app, pid, std::path::PathBuf::from(&instance), launch_id, move || watched.proc.alive());
    }
    emit(app, 1.0, Some(&format!("Minecraft running (PID {pid})")), false);
    if let Some(mode) = launch_mode(&hub_state(app)["settings"]) {
        crate::shell::handle_command(app, json!({ "cmd": "launched", "mode": mode }));
    }
    crate::slog!("[play] game pid {pid} up (shell started it)");
    crate::gamelog::game_started(app, pid, &game_log, &game.profile);
    let app = app.clone();
    std::thread::Builder::new()
        .name("sour-play-watch".into())
        .spawn(move || watch(&app, game, track))
        .ok();
    Ok(())
}

/// The track job: the profile's last-played time, and the
/// playtime watch (watch.rs) on its own thread. The receiver hears once the session row is written.
fn rust_track(app: &AppHandle, pid: u32, profile_id: &str, profile_name: &str, instance: &str) -> mpsc::Receiver<Value> {
    let state = hub_state(app);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let profiles = state["profiles"].as_array().cloned().unwrap_or_default();
    let mut version = String::new();
    if let Some(i) = profiles.iter().position(|p| crate::launch::jstr(&p["id"]) == profile_id) {
        version = crate::launch::jstr(&profiles[i]["gameVersion"]);
        let path = vec!["profiles".to_string(), i.to_string(), "lastPlayedAt".to_string()];
        let _ = tauri::async_runtime::block_on(crate::actions::set_many(app, vec![(path, json!(now))]));
    }
    let accounts = state["accounts"].as_array().cloned().unwrap_or_default();
    let active = crate::launch::jstr(&state["activeAccountId"]);
    let account = crate::accounts::active_account(&state["accounts"], &active).map(|a| crate::launch::jstr(&a["uuid"])).unwrap_or_default();
    let known: Vec<Value> = accounts.iter().map(|a| a["uuid"].clone()).filter(|u| u.as_str().is_some_and(|s| !s.is_empty())).collect();
    let ask = json!({
        "pid": pid,
        "dataDir": crate::launch::jstr(&state["settings"]["dataDirectory"]),
        "startedAt": now,
        "profile": profile_name,
        "version": version,
        "instance": instance,
        "account": account,
        "accounts": known,
    });
    let (tx, rx) = mpsc::channel();
    match crate::watch::check(&ask) {
        Ok(()) => {
            let spawned = std::thread::Builder::new().name(format!("sour-watch-{pid}")).spawn(move || {
                crate::watch::watch(&ask, |kind, body| {
                    if kind == "helper.game.watched" {
                        let _ = tx.send(body);
                    }
                });
            });
            if let Err(e) = spawned {
                crate::slog!("[play] no playtime watch for {pid}: {e}");
            }
        }
        Err(why) => crate::slog!("[play] no playtime watch for {pid}: {why}"),
    }
    rx
}

/// The monitor's tail: wait for the game, give the playtime watch its moment, then update the roster.
fn watch(app: &AppHandle, game: Arc<Game>, track: mpsc::Receiver<Value>) {
    while !game.proc.wait(1000) {}
    crate::slog!("[play] game pid {} ended", game.proc.pid);
    if let Some(ready) = &game.modern_ready {
        fall_back_from_java21_if_it_crashed(app, &game, ready);
    }
    fall_back_from_threatengl_if_it_crashed(app, &game);
    // The page must not say "Ready" before the Playtime page could read the session row.
    if track.recv_timeout(Duration::from_secs(10)).is_err() {
        crate::slog!("[play] the playtime watch for pid {} did not report within 10 s", game.proc.pid);
    }
    let still_up = with(|c| {
        c.games.retain(|g| !Arc::ptr_eq(g, &game));
        // Stopping a RUNNING game unwinds here: this is the only place that knows the kill has landed.
        c.cancelling = false;
        alive_count(c)
    });
    if crate::discord::owned() {
        crate::discord::game_ended();
    }
    // The game closed itself to restart: Play again for the same
    // profile, through the whole launch, so the beta library, session and core mods are prepared exactly as before.
    // Before gamesEnded, so a "close the launcher when games end" setting does not close the one that relaunches.
    if take_restart_request(&game.instance) {
        crate::slog!("[play] game pid {} asked for a restart - launching {:?} again", game.proc.pid, game.profile);
        match relaunch(app, &game.profile_id) {
            None => return,
            Some(why) => {
                crate::slog!("[play] restart refused: {why}");
                push(app, error_body(&format!("Minecraft closed to restart, but couldn’t start again: {why}")));
            }
        }
    }
    if still_up == 0 {
        crate::shell::handle_command(app, json!({ "cmd": "gamesEnded" }));
    }
    let status = if still_up > 0 {
        format!("Minecraft running ({still_up} window{})", if still_up == 1 { "" } else { "s" })
    } else {
        "Ready to launch".into()
    };
    emit(app, 0.0, Some(&status), false);
    push(app, live_state(app));
}

/// The file a game writes just before it closes itself to be started again (`VulkanOptIn.requestRestart`).
pub const RESTART_REQUEST: &str = "restart-request.txt";

/// True once for a restart request the game wrote in the last two minutes; an older one is a leftover (a game that
/// asked and was then killed, a launcher that was closed meanwhile) and is only removed.
fn take_restart_request(instance: &str) -> bool {
    if instance.is_empty() {
        return false;
    }
    let file = std::path::Path::new(instance).join("sourclient").join(RESTART_REQUEST);
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(120));
    let existed = file.is_file();
    if existed {
        let _ = std::fs::remove_file(&file);
    }
    existed && fresh
}

/// Plays the profile with this id again: makes it the active profile if the launcher moved on, then the Play button's own start.
/// None = started, else why not.
fn relaunch(app: &AppHandle, id: &str) -> Option<String> {
    let state = hub_state(app);
    let active = state["activeProfileId"].as_str().unwrap_or("");
    match crate::profiles::by_id(&state, id) {
        None => return Some("the profile is gone".into()),
        Some(p) if id != active => {
            let set = vec![(vec!["activeProfileId".to_string()], json!(id))];
            if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, set)) {
                return Some(format!("couldn’t select \"{}\": {e}", crate::profiles::profile_name(p)));
            }
        }
        Some(_) => {}
    }
    tauri::async_runtime::block_on(start(app, None))
}

/// Not stopped by the player, a non-zero exit, and no `status=ready` in the
/// marker the mod writes on reaching a menu or a world. An unreadable marker means the game got far enough to write
/// it, which is not the early crash this is for.
fn crashed_before_ready(ready: &std::path::Path, exit_code: i32, stopped_by_player: bool) -> bool {
    if stopped_by_player || exit_code == 0 {
        return false;
    }
    if !ready.is_file() {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(ready) else { return false };
    let status = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && !l.starts_with('!'))
        .find_map(|l| l.split_once(['=', ':']).filter(|(k, _)| k.trim() == "status").map(|(_, v)| v.trim().to_string()))
        .unwrap_or_default();
    !status.eq_ignore_ascii_case("ready")
}

/// "Run on Java 21" is an experiment, so a Java 21 launch that
/// crashed before a menu turns the profile's switch off and says so; the next Play starts on Java 8.
fn fall_back_from_java21_if_it_crashed(app: &AppHandle, game: &Game, ready: &std::path::Path) {
    let code = game.proc.exit_code();
    let stopped = with(|c| c.cancel_requested);
    if !crashed_before_ready(ready, code, stopped) {
        return;
    }
    let state = hub_state(app);
    let profiles = state["profiles"].as_array().cloned().unwrap_or_default();
    let changes: Vec<(Vec<String>, Value)> = profiles
        .iter()
        .enumerate()
        .filter(|(_, p)| crate::launch::jstr(&p["id"]) == game.profile_id)
        .map(|(i, _)| (vec!["profiles".to_string(), i.to_string(), "javaMajor".to_string()], json!(crate::java189::JAVA8)))
        .collect();
    if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, changes)) {
        crate::slog!("[play] could not turn Run on Java 21 off for {}: {e}", game.profile);
    }
    crate::bsession::launcher_log(&crate::launch::jstr(&state["settings"]["dataDirectory"]), "launch.log", &[format!(
        "Java 21 crashed before the menu (exit {code}) for {}; Run on Java 21 turned off, next launch uses Java 8.", game.profile)]);
    let mut body = serde_json::Map::new();
    body.insert("status".into(), json!(format!(
        "Minecraft crashed while starting on Java 21, so {} is back on Java 8. Press Play to start it the usual way.", game.profile)));
    push(app, payload("launch.notice", body));
}

/// A 1.21.11 start that died because ThreatenGL forced an OpenGL 4.6 context the driver cannot make
/// (glfallback.rs): leave ThreatenGL out of this instance from now on and say so. The next Play just works.
fn fall_back_from_threatengl_if_it_crashed(app: &AppHandle, game: &Game) {
    let code = game.proc.exit_code();
    let stopped = with(|c| c.cancel_requested);
    if !crate::glfallback::after_exit(std::path::Path::new(&game.instance), code, stopped) {
        return;
    }
    let state = hub_state(app);
    crate::bsession::launcher_log(&crate::launch::jstr(&state["settings"]["dataDirectory"]), "launch.log", &[format!(
        "{}: the graphics driver has no OpenGL 4.6 (exit {code}); ThreatenGL left out of this profile from now on.", game.profile)]);
    let mut body = serde_json::Map::new();
    body.insert("status".into(), json!(format!(
        "Minecraft couldn’t start because your graphics driver doesn’t support OpenGL 4.6, which the ThreatenGL          speed mod asks for. {} now starts without it. Press Play again.", game.profile)));
    push(app, payload("launch.notice", body));
}

/// A launch in flight kills only what it started; otherwise Stop kills every game.
fn cancel(app: &AppHandle) {
    let targets = with(|c| {
        c.cancel_requested = true;
        c.cancelled_at = Some(Instant::now());
        // Only claim to be cancelling something that is actually happening.
        c.cancelling = c.running || alive_count(c) > 0;
        let targets: Vec<Arc<Game>> = if c.running { c.launching.iter().cloned().collect() } else { c.games.clone() };
        c.running = false;
        targets
    });
    for game in targets {
        if game.proc.alive() {
            // On its own thread: a JVM in early startup takes seconds to go, and inline that reads as a freeze.
            std::thread::spawn(move || {
                game.proc.kill();
                game.proc.wait(30_000);
            });
        }
    }
    emit(app, 0.0, Some("Launch cancelled"), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java21_crash_before_ready_reads_like_modern_java_189() {
        let dir = std::env::temp_dir().join(format!("sour-ready-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ready = dir.join("runtime-status.properties");
        let _ = std::fs::remove_file(&ready);
        assert!(crashed_before_ready(&ready, 1, false), "no marker + crash = fall back");
        assert!(!crashed_before_ready(&ready, 0, false), "clean exit");
        assert!(!crashed_before_ready(&ready, 1, true), "the player stopped it");
        std::fs::write(&ready, "# written
status = Ready
").unwrap();
        assert!(!crashed_before_ready(&ready, 1, false), "crashed after the menu");
        std::fs::write(&ready, "status=starting
").unwrap();
        assert!(crashed_before_ready(&ready, 1, false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restart_request_is_taken_once_and_only_when_fresh() {
        let dir = std::env::temp_dir().join(format!("sour-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("sourclient").join(RESTART_REQUEST);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let instance = dir.to_string_lossy().to_string();
        assert!(!take_restart_request(&instance), "no file, no restart");
        std::fs::write(&file, "requested").unwrap();
        assert!(take_restart_request(&instance));
        assert!(!file.exists(), "taken = removed");
        assert!(!take_restart_request(&instance), "only once");
        std::fs::write(&file, "requested").unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(600);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
        assert!(!take_restart_request(&instance), "a leftover from long ago isn’t a restart");
        assert!(!file.exists(), "but it’s cleared");
        assert!(!take_restart_request(""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tree_kill_order_is_deepest_first() {
        // 10 = the java8path stub, 11 = the JVM, 12 = something the JVM started; 20 is unrelated, 0 is idle.
        let pairs = [(10, 1), (11, 10), (12, 11), (20, 1), (0, 0), (13, 10)];
        assert_eq!(tree_below(10, &pairs), vec![12, 11, 13]);
        assert!(tree_below(20, &pairs).is_empty());
    }

    #[test]
    fn refusal_table_matches_java() {
        assert_eq!(second_launch_refusal(false, false, false, None), None);
        assert_eq!(
            second_launch_refusal(true, false, false, None).unwrap(),
            "Minecraft is already running. Close it first, or get Sour Gold to play several games at once."
        );
        assert_eq!(
            second_launch_refusal(true, false, true, Some("g")).unwrap(),
            "Minecraft is already running. Turn on “Run more than one game” in Settings to open a second one."
        );
        assert_eq!(
            second_launch_refusal(true, true, true, Some("Skyblock")).unwrap(),
            "“Skyblock” is already running. Duplicate the profile to run it twice."
        );
        assert_eq!(second_launch_refusal(true, true, true, None), None);
    }

    #[test]
    fn readiness_matches_java() {
        let sign_in = Some("Sign in with a Microsoft account before launching.");
        assert_eq!(not_ready_reason(&json!({})), sign_in);
        let local = json!({ "accounts": [{ "id": "a", "uuid": "u", "type": "local" }], "profiles": [{ "id": "p" }] });
        assert_eq!(not_ready_reason(&local), sign_in);
        let blank = json!({ "accounts": [{ "id": "a", "uuid": " ", "type": "Microsoft" }], "profiles": [{ "id": "p" }] });
        assert_eq!(not_ready_reason(&blank), sign_in);
        // The active id misses: it falls back to the first account, and to the first profile.
        let ok = json!({ "activeAccountId": "zz", "accounts": [{ "id": "a", "uuid": "u", "type": "Microsoft" }],
                         "activeProfileId": "zz", "profiles": [{ "id": "p" }] });
        assert_eq!(not_ready_reason(&ok), None);
        let no_profile = json!({ "accounts": [{ "id": "a", "uuid": "u", "type": "Microsoft" }], "profiles": [] });
        assert_eq!(not_ready_reason(&no_profile), Some("No profile selected."));
    }

    #[test]
    fn launch_mode_matches_the_window_closer() {
        assert_eq!(launch_mode(&json!({})), Some("minimize"));
        assert_eq!(launch_mode(&json!({ "keepLauncherOpen": true })), None);
        assert_eq!(launch_mode(&json!({ "launchAction": " TRAY " })), Some("tray"));
        assert_eq!(launch_mode(&json!({ "launchAction": "close", "keepLauncherOpen": true })), Some("close"));
        assert_eq!(launch_mode(&json!({ "launchAction": "keep_open" })), None);
        assert_eq!(launch_mode(&json!({ "launchAction": "bogus" })), Some("minimize"));
    }

    #[test]
    fn push_bodies_match_java_order() {
        assert_eq!(progress_body(0.0, Some("Preparing…"), true).to_string(), r#"{"progress":0.0,"status":"Preparing…","busy":true,"type":"launch.progress"}"#);
        assert_eq!(progress_body(-1.0, None, true).to_string(), r#"{"busy":true,"type":"launch.progress"}"#);
        assert_eq!(stage_body("session", "x").to_string(), r#"{"stage":"session","status":"x","busy":true,"type":"launch.progress"}"#);
        assert_eq!(error_body("bad").to_string(), r#"{"status":"bad","error":true,"busy":false,"type":"launch.progress"}"#);
        assert!(plan_body().to_string().starts_with(r#"{"steps":[{"id":"session","label":"Checking your session"}"#));
        assert!(plan_body().to_string().ends_with(r#""type":"launch.plan"}"#));
    }
}
