//! SourClient launcher - Tauri shell.
//!
//! The page (`src/main/resources/webui`, staged by build.rs) calls the `bridge_call` command. `window.*`
//! actions are answered here; everything else by `actions::handle`. The window rules live in `shell.rs`.
//!
//! Dev environment (all optional):
//!   SOUR_HELPER_HOME   the home (~/.sourclient lives in it) for a dev run (default: a scratch home under
//!                      %LOCALAPPDATA%); only the installed launcher uses the real one (install.rs).
//!   SOUR_WINDOW_POS    "x,y" physical px for the window   (e.g. a second monitor)
//!   SOUR_NO_FOCUS      "1": no window ever takes focus    (ALWAYS set it in a test run)

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod log;
mod maclights;
mod armlwjgl;
mod accounts;
mod gamekey;
mod checkin;
mod shared;
mod discord;
mod actions;
mod appearance;
mod assetscope;
mod cloak;
mod cloakfiles;
mod cloakimg;
mod betajar;
mod coremods;
mod devbuild;
mod curseforge;
mod exports;
mod friends;
mod gamefiles;
mod gamelog;
mod serverping;
mod glfallback;
mod profcopy;
mod gif;
mod http;
mod imports;
mod importconv;
mod jjson;
mod modlocal;
mod modpack;
mod modrinth;
mod msauth;
mod layout;
mod dpapi;
mod install;
mod java189;
mod javasel;
mod launch;
mod natives;
mod play;
mod run;
mod ingame;
mod perfshare;
mod playtime;
mod prepare;
mod profiles;
mod profmods;
mod packs;
mod seed;
mod session;
mod signin;
mod skin;
mod handshake;
mod heads;
mod home;
mod servericons;
mod branding;
mod backend;
mod bsession;
mod settings;
mod state;
mod statestore;
mod shell;
mod shot;
mod shots;
mod creators;
mod discordlink;
mod notifs;
mod privacy;
mod meinfo;
mod signflow;
mod lfacts;
mod linuxtools;
mod launchsession;
mod prelaunch;
mod capepub;
mod registry;
mod report;
mod standing;
mod temurin;
mod timing;
mod update;
mod version;
mod watch;
#[cfg(not(windows))]
mod tokenlock;
#[cfg(not(windows))]
mod unixdesk;
#[cfg(not(windows))]
mod unixproc;

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Pushes that arrive before the page has subscribed are held here, then replayed. Pushes are sent at
/// startup (branding, standing) while WebView2 is still loading the page; an emit then is lost.
#[derive(Default)]
pub struct PushQueue {
    ready: AtomicBool,
    held: Mutex<Vec<Value>>,
}

impl PushQueue {
    pub fn push(&self, app: &tauri::AppHandle, payload: Value) {
        // Before the page can see it: any picture this push points at must be loadable (assetscope.rs).
        assetscope::grant_from(app, &payload.to_string());
        if !self.ready.load(Ordering::Acquire) {
            let mut held = self.held.lock().unwrap();
            // Re-check under the lock: page_ready may have flipped the flag and drained meanwhile.
            if !self.ready.load(Ordering::Acquire) {
                held.push(payload);
                return;
            }
        }
        let _ = app.emit("sour-push", payload);
    }
}

fn ok() -> Result<String, String> {
    Ok(json!({ "ok": true }).to_string())
}

/// `window.*` - owned by the shell.
async fn window_action(window: &WebviewWindow, action: &str, request: &Value) -> Result<String, String> {
    let fail = |e: tauri::Error| format!("500: {e}");
    match action {
        "window.minimize" => window.minimize().map_err(fail).and_then(|_| ok()),
        "window.maximizeToggle" => {
            if window.is_maximized().map_err(fail)? {
                window.unmaximize().map_err(fail)?;
            } else {
                window.maximize().map_err(fail)?;
            }
            ok()
        }
        // Not a plain exit: closing while a game runs hides to the tray instead, because the
        // playtime row and the in-session sync are still owed. Same rule as SourWebLauncher.
        "window.close" => {
            shell::request_close(window.app_handle()).await;
            ok()
        }
        // The account menu's Quit: the tray's Exit (a running game keeps running; it is its own process).
        "window.quit" => {
            window.app_handle().exit(0);
            ok()
        }
        // macOS: the page's scale, so the red/yellow/green buttons sit centred on its top bar (maclights.rs).
        "window.macLights" => {
            maclights::set_scale(window, request.get("scale").and_then(Value::as_f64).unwrap_or(0.0));
            Ok(json!({ "ok": true, "fullscreen": window.is_fullscreen().unwrap_or(false) }).to_string())
        }
        "window.state" => {
            let maximized = window.is_maximized().map_err(fail)?;
            Ok(json!({ "ok": true, "maximized": maximized }).to_string())
        }
        // Same edge bits as SourWebFrame: 1 west, 2 east, 4 north, 8 south, 0 = move.
        // The OS runs the move/resize loop itself, so Aero Snap comes for free.
        "window.gestureStart" => {
            use tauri_runtime::ResizeDirection as D;
            let edges = request.get("edges").and_then(Value::as_i64).unwrap_or(0);
            let direction = match edges {
                0 => None,
                1 => Some(D::West),
                2 => Some(D::East),
                4 => Some(D::North),
                8 => Some(D::South),
                5 => Some(D::NorthWest),
                6 => Some(D::NorthEast),
                9 => Some(D::SouthWest),
                10 => Some(D::SouthEast),
                other => return Err(format!("400: bad edges {other}")),
            };
            match direction {
                None => window.start_dragging().map_err(fail)?,
                Some(_) if window.is_maximized().unwrap_or(false) => {}
                Some(d) => window.as_ref().window().start_resize_dragging(d).map_err(fail)?,
            }
            ok()
        }
        "window.gestureEnd" => ok(),
        "window.zoom" => {
            let percent = request.get("percent").and_then(Value::as_f64).unwrap_or(100.0).clamp(50.0, 200.0);
            window.set_zoom(percent / 100.0).map_err(fail)?;
            ok()
        }
        other => Err(format!("404: No handler for action: {other}")),
    }
}

#[tauri::command]
async fn bridge_call(window: WebviewWindow, request: String) -> Result<String, String> {
    let parsed: Value = serde_json::from_str(&request).map_err(|e| format!("400: {e}"))?;
    let action = parsed.get("action").and_then(Value::as_str).unwrap_or("").to_string();
    let t0 = std::time::Instant::now();
    if action.starts_with("window.") {
        let answer = window_action(&window, &action, &parsed).await;
        timing::took(&action, t0);
        return answer;
    }
    if let Some(answer) = actions::handle(window.app_handle(), &action, &parsed).await {
        timing::took(&action, t0);
        // Before the page can see it: any picture this answer points at must be loadable (assetscope.rs).
        if let Ok(text) = &answer {
            assetscope::grant_from(window.app_handle(), text);
        }
        return answer;
    }
    slog!("[shell] no handler for {action}");
    Err(format!("404: No handler for action: {action}"))
}

/// The page has subscribed to `sour-push`; replay whatever arrived before it could.
#[tauri::command]
fn page_ready(app: tauri::AppHandle, queue: tauri::State<'_, PushQueue>) {
    let held = {
        let mut held = queue.held.lock().unwrap();
        queue.ready.store(true, Ordering::Release);
        std::mem::take(&mut *held)
    };
    slog!("[shell] page ready - replaying {} held push(es)", held.len());
    timing::line("page subscribed (page_ready)");
    for payload in held {
        let _ = app.emit("sour-push", payload);
    }
}

/// Every `SOUR_RUST_<NAME>` switch, always ON: "off" would be a dead page, so an old `=0` left in an environment is
/// overridden and logged. Set before anything starts, so every check reads the same answer.
pub const RUST_PATHS: &[&str] = &[
    "PROFILES", "SESSION", "ACCOUNTS", "SETTINGS", "PREPARE", "INSTALL", "EXPORTS", "COREMODS", "FILES", "VERSION", "TEMURIN",
    "SPAWN", "WATCH", "DISCORD", "PLAY", "POLLERS", "UPDATE", "BRANDING", "REGISTRY", "ME", "FACTS",
];

fn default_rust_paths() {
    let mut off = Vec::new();
    for name in RUST_PATHS {
        let key = format!("SOUR_RUST_{name}");
        if std::env::var(&key).is_ok_and(|v| v != "1") {
            off.push(*name);
        }
        std::env::set_var(&key, "1");
    }
    if !off.is_empty() {
        eprintln!("[shell] ignored SOUR_RUST_*=0 for {} (there is no Java to fall back to)", off.join(", "));
    }
}

fn main() {
    timing::start();
    default_rust_paths();
    let mut builder = tauri::Builder::default();
    // FIRST, so a second launch never gets as far as opening a second state hub. A test run on its own
    // home (SOUR_HELPER_HOME) has its own state hub, so it skips the lock: otherwise it would hand itself
    // to the installed launcher and pop that window up in front of a running game.
    if std::env::var_os("SOUR_HELPER_HOME").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Double-clicking the shortcut again: the usual reason is that they could not find the
            // window. Raise it, and cancel a pending "exit when the game ends".
            shell::restore(app, true);
        }));
    }
    builder
        .plugin(tauri_plugin_notification::init())
        .manage(PushQueue::default())
        .manage(shots::Shots::default())
        .manage(shell::WindowRules::default())
        .manage(session::Sessions::default())
        .manage(heads::Heads::default())
        .manage(standing::Standing::default())
        .manage(friends::Friends::default())
        .manage(skin::Skins::default())
        .manage(cloak::Cloaks::default())
        .manage(handshake::Handshakes::default())
        .manage(bsession::Tokens::default())
        .manage(meinfo::MeCache::default())
        .manage(signflow::Flow::default())
        .invoke_handler(tauri::generate_handler![bridge_call, page_ready])
        .setup(|app| {
            // A Mac brings every new app to the front by itself; a test run (SOUR_NO_FOCUS=1) stays behind instead.
            #[cfg(target_os = "macos")]
            if shell::no_focus() {
                app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
            }
            log::open(&install::home());
            timing::line("setup: log open");
            app.manage(state::StateHub::open(&install::home()));
            timing::line("setup: state hub open");
            // Home's screenshots and Quick join's server pings start now, not when the page first asks (timing.rs).
            shots::prefetch(app.handle());
            serverping::prefetch(app.handle());
            boot(app.handle());
            checkin::start(app.handle());
            perfshare::start(app.handle());
            standing::start_poller(app.handle());
            friends::start(app.handle());
            discord::start(app.handle());
            meinfo::start_identity_refresh(app.handle());
            if branding::enabled() {
                branding::refresh(app.handle());
            }

            let position = std::env::var("SOUR_WINDOW_POS").ok().and_then(|pos| {
                let (x, y) = pos.split_once(',')?;
                Some(PhysicalPosition::new(x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
            });
            // The page is drawn on a 1440 x 880 canvas, so that is its first size and the minimum keeps the
            // same shape.
            let (page, size, min) = ("v2/index.html", (1440.0, 880.0), (1152.0, 704.0));
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.into()))
                .title("Sour Client");
            // macOS: an undecorated window has square corners and no traffic lights. A native
            // frame with its title bar laid OVER the page keeps the page's own top bar, and gives the rounded
            // corners, shadow and red/yellow/green buttons every Mac app has. The page hides its Windows-style
            // buttons on a Mac (`html.mac`, live.js). maclights.rs centres the lights on the page's top bar.
            #[cfg(target_os = "macos")]
            let builder = builder
                .decorations(true)
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true);
            // The buttons are placed by maclights.rs from the page's scale, not here: a fixed position sat above
            // the top bar's centre on any window smaller than the 1440 x 880 canvas.
            #[cfg(not(target_os = "macos"))]
            let builder = builder.decorations(false);
            let window = builder
                .inner_size(size.0, size.1)
                .min_inner_size(min.0, min.1)
                // Built hidden so a SOUR_WINDOW_POS move happens before anything is on screen.
                .visible(false)
                // The page takes HTML5 drops (mod jars); Tauri's own handler would swallow them.
                .disable_drag_drop_handler()
                // Test runs must never take focus (SOUR_NO_FOCUS=1).
                .focused(!shell::no_focus())
                .build()?;
            if let Some(position) = position {
                window.set_position(position)?;
            }
            fit_to_screen(&window, size, min, position.is_none());
            install_window_events(&window);
            shell::install_tray(app.handle())?;
            window.show()?;
            timing::line("window shown");
            shot::start_if_requested(&window);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri app")
        .run(|_app, event| match event {
            // Closing the last window must not end the app while it hides to the tray.
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            _ => {}
        });
}

/// The start-up work: the one-time token scrub of old logs, folding in game sessions the launcher never saw end, and
/// renewing a stale Microsoft session now rather than at the moment of launch.
fn boot(app: &tauri::AppHandle) {
    let hub = app.state::<state::StateHub>();
    let data = hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let active_id = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let active = hub.get(&["accounts"]).and_then(|l| l.as_array().and_then(|l| l.iter().find(|a| a["id"].as_str() == Some(active_id.as_str())).cloned()));
    let handle = app.clone();
    std::thread::spawn(move || {
        if !data.is_empty() {
            let t0 = std::time::Instant::now();
            statestore::scrub_historic_tokens(std::path::Path::new(&data));
            timing::took("boot: old-log token scrub", t0);
            let t0 = std::time::Instant::now();
            watch::reconcile_pending(&data);
            timing::took("boot: unfinished game sessions folded in", t0);
        }
        if let Some(account) = active {
            let t0 = std::time::Instant::now();
            launchsession::refresh_in_background(&handle, &account);
            timing::took("boot: Microsoft session check started", t0);
        }
    });
}

/// The window's first size, shrunk to the screen it opens on. 1440 x 880 with a 1152 x 704 minimum is wider than
/// a 1024 x 768 screen, and at 150% scaling a 1366 x 768 laptop has only ~910 x 480
/// logical px. The page scales its 1440 x 880 canvas to whatever it gets, so a smaller window only draws smaller.
/// The size keeps the canvas's shape and leaves 5% of the work area free; the minimum never exceeds it.
fn fit_to_screen(window: &WebviewWindow, size: (f64, f64), min: (f64, f64), centre: bool) {
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let work = monitor.work_area().size.to_logical::<f64>(scale);
    let fits = |w: f64, h: f64| w <= work.width * 0.95 && h <= work.height * 0.95;
    if fits(size.0, size.1) {
        return;
    }
    let k = (work.width * 0.95 / size.0).min(work.height * 0.95 / size.1);
    let (w, h) = ((size.0 * k).floor(), (size.1 * k).floor());
    let (mw, mh) = (min.0.min(w), min.1.min(h));
    let _ = window.set_min_size(Some(tauri::LogicalSize::new(mw, mh)));
    let _ = window.set_size(tauri::LogicalSize::new(w, h));
    if centre {
        let _ = window.center();
    }
    log::line(&format!("[shell] window fitted to the screen: {w}x{h} (work area {}x{} at {scale}x)", work.width, work.height));
}

/// Maximize changes the page's restore icon and corner insets. Focus coming
/// back means the person brought the window back themselves.
fn install_window_events(window: &WebviewWindow) {
    let last = Arc::new(AtomicBool::new(window.is_maximized().unwrap_or(false)));
    let handle = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Resized(_) => {
            // AppKit lays the title bar out again on a resize; put the Mac buttons back on the bar.
            maclights::apply(&handle);
            // minimized (from the title bar, the taskbar or "Minimize launcher" on game launch): low-memory hint
            let hidden = handle.is_minimized().unwrap_or(false) || !handle.is_visible().unwrap_or(true);
            shell::memory_low(&handle, hidden);
            let now = handle.is_maximized().unwrap_or(false);
            if last.swap(now, Ordering::Relaxed) != now {
                let queue = handle.state::<PushQueue>();
                queue.push(handle.app_handle(), json!({ "type": "window", "maximized": now }));
            }
        }
        tauri::WindowEvent::Focused(false) | tauri::WindowEvent::ScaleFactorChanged { .. } | tauri::WindowEvent::ThemeChanged(_) => maclights::apply(&handle),
        tauri::WindowEvent::Focused(true) => {
            maclights::apply(&handle);
            // A focused window is on screen: never leave its page with rendering paused (shell::memory_low).
            shell::memory_low(&handle, false);
            shell::user_brought_back(handle.app_handle())
        }
        // Alt+F4 / taskbar close go through the same rule as the page's X.
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let app = handle.app_handle().clone();
            tauri::async_runtime::spawn(async move { shell::request_close(&app).await });
        }
        _ => {}
    });
}
