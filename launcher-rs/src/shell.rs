//! What the WINDOW does - around a launch, on close, from the tray - plus the Microsoft sign-in
//! window.

use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;

const TRAY_ID: &str = "main";
/// Each sign-in window is `signin-<gen>`, gen counted per sign-in. One label for every window
/// let a superseded window's late Destroyed event cancel the NEW sign-in: close and reopen are
/// milliseconds apart, the destroy lands after, and it read as the person closing the window that had
/// just opened.
const SIGNIN_PREFIX: &str = "signin";

fn signin_label(gen: u64) -> String {
    format!("{SIGNIN_PREFIX}-{gen}")
}

#[derive(Default)]
pub struct WindowRules {
    /// "Fully close launcher" on launch: window AND tray icon go, and the process exits by itself
    /// when the last game does. It still lives meanwhile, invisibly, because the
    /// launch monitor writes the playtime row and runs the in-session sync.
    exit_when_games_end: AtomicBool,
    /// Minimize / hide to tray on launch: bring the window BACK when the last game closes
    /// - but only if the launch put it away and the person has not since.
    restore_when_games_end: AtomicBool,
}

/// SOUR_NO_FOCUS=1: a test run - no window may take focus (never steal it from a game being played).
/// Unset in a real launch, where the person clicked the shortcut and expects the window.
pub fn no_focus() -> bool {
    std::env::var("SOUR_NO_FOCUS").as_deref() == Ok("1")
}

fn rules(app: &AppHandle) -> tauri::State<'_, WindowRules> {
    app.state::<WindowRules>()
}

fn notify(app: &AppHandle, body: &str) {
    if let Err(e) = app.notification().builder().title("Sour Client").body(body).show() {
        slog!("[shell] notification failed: {e}");
    }
}

fn set_tray_visible(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(visible);
    }
}

/// Bring the window back. `cancel_exit` is for a deliberate reopen (tray, second launch), which
/// also cancels a pending "exit when the game ends".
pub fn restore(app: &AppHandle, cancel_exit: bool) {
    if cancel_exit {
        rules(app).exit_when_games_end.store(false, Ordering::Relaxed);
    }
    set_tray_visible(app, true);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        memory_low(&window, false);
        if !no_focus() {
            let _ = window.set_focus();
        }
    }
}

pub fn user_brought_back(app: &AppHandle) {
    rules(app).restore_when_games_end.store(false, Ordering::Relaxed);
}

fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
        memory_low(&window, true);
    }
}

/// Tell WebView2 how hard to hold on to memory: LOW while nobody can see the window
/// (minimized, or hidden to the tray), NORMAL once it is back. LOW trims caches and asks the browser
/// processes to give memory back; script keeps running, so pushes during a game still arrive - this is
/// not TrySuspend. Only the change is sent, so a stream of Resized events costs nothing.
pub fn memory_low(window: &tauri::WebviewWindow, low: bool) {
    static LOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if LOW.swap(low, Ordering::Relaxed) == low {
        return;
    }
    // WebKitGTK has no memory-target hint like WebView2's; the window just stays as it is.
    #[cfg(not(windows))]
    let _ = window;
    #[cfg(windows)]
    {
        let sent = window.with_webview(move |w| {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            };
            use windows_core::Interface;
            let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
            // msedgewebview2 kept using GPU with the launcher in the tray. Hiding the HWND does not tell
            // WebView2 the page is hidden, so the home page's animations kept being drawn for nobody. IsVisible
            // false stops rendering (the page sees visibilityState 'hidden', rAF and CSS animations pause); script
            // and pushes keep running, timers are throttled. Restored with the window.
            // SAFETY: as below.
            match unsafe { w.controller().SetIsVisible(!low) } {
                Ok(()) => eprintln!("[shell] webview rendering {}", if low { "paused (hidden)" } else { "on" }),
                Err(e) => eprintln!("[shell] webview visibility not set: {e}"),
            }
            // SAFETY: plain COM calls on the live controller, made on the webview's own thread by with_webview.
            let done = unsafe {
                w.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()).and_then(|c| c.SetMemoryUsageTargetLevel(level))
            };
            match done {
                Ok(()) => eprintln!("[shell] webview memory target {}", if low { "low" } else { "normal" }),
                // an older runtime without ICoreWebView2_19: nothing to do, the window just keeps its memory
                Err(e) => eprintln!("[shell] webview memory target not set: {e}"),
            }
        });
        if let Err(e) = sent {
            eprintln!("[shell] webview memory target not sent: {e}");
        }
    }
}

fn window_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

/// The page's X, Alt+F4, the taskbar: hide to the tray while a game runs, otherwise quit.
pub async fn request_close(app: &AppHandle) {
    // The games play.rs started.
    let alive = crate::play::game_alive();
    if alive {
        hide(app);
        notify(app, "Minecraft is still running. Sour Client is waiting in the tray.");
    } else {
        app.exit(0);
    }
}

/// A window command (`launched`, `gamesEnded`, `signin.*`) from play.rs or signflow.rs.
pub fn handle_command(app: &AppHandle, command: Value) {
    if command.get("cmd").and_then(Value::as_str) == Some("launch.shadow") {
        // Off the main thread and off the reader: building a command reads json files from disk.
        std::thread::spawn(move || crate::launch::shadow_compare(&command));
        return;
    }
    let app = app.clone();
    // Window work runs on the main thread, never on the caller's.
    let _ = app.clone().run_on_main_thread(move || {
        let cmd = command.get("cmd").and_then(Value::as_str).unwrap_or("");
        // signin.* carry Microsoft URLs with codes in them - name the command only.
        slog!("[shell] command {cmd} {}", if cmd.starts_with("signin") { "" } else { command.get("mode").and_then(Value::as_str).unwrap_or("") });
        match cmd {
            "launched" => on_launched(&app, command.get("mode").and_then(Value::as_str).unwrap_or("minimize")),
            "gamesEnded" => on_games_ended(&app),
            "signin.navigate" => signin_navigate(&app, &command),
            "signin.close" => signin_close(&app),
            other => slog!("[shell] unknown shell command {other:?}"),
        }
    });
}

fn on_launched(app: &AppHandle, mode: &str) {
    let rules = rules(app);
    match mode {
        "close" => {
            hide(app);
            set_tray_visible(app, false);
            rules.exit_when_games_end.store(true, Ordering::Relaxed);
        }
        "tray" => {
            hide(app);
            rules.restore_when_games_end.store(true, Ordering::Relaxed);
            notify(app, "Minecraft launched. Sour Client is waiting in the tray.");
        }
        "keep" => {}
        _ => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.minimize();
            }
            rules.restore_when_games_end.store(true, Ordering::Relaxed);
        }
    }
}

fn on_games_ended(app: &AppHandle) {
    let rules = rules(app);
    if rules.exit_when_games_end.load(Ordering::Relaxed) {
        if !window_visible(app) {
            app.exit(0);
        }
    } else if rules.restore_when_games_end.swap(false, Ordering::Relaxed) {
        restore(app, false);
    }
}

pub fn install_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Sour Client", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", "Exit Sour Client", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &exit])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Sour Client")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => restore(app, true),
            "exit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                restore(tray.app_handle(), true);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Hides the X on Microsoft's own card - the window has its own. If Microsoft renames it the X just
/// comes back, and still only cancels.
const HIDE_PAGE_CLOSE: &str = "(function(){if(document.getElementById('sour-hide-close'))return;\
var s=document.createElement('style');s.id='sour-hide-close';\
s.textContent='#close-button,[data-testid=\"dismissIcon\"]{visibility:hidden!important;pointer-events:none!important}';\
(document.head||document.documentElement).appendChild(s);})();";

fn is_microsoft(url: &tauri::Url) -> bool {
    url.host_str()
        .map(|h| h.ends_with(".live.com") || h.ends_with(".microsoftonline.com") || h.ends_with(".microsoft.com"))
        .unwrap_or(false)
}

/// A URL that may be the code redirect.
fn report_redirect(app: &AppHandle, url: String, gen: u64) {
    crate::signflow::window_redirect(app, &url, gen);
}

fn signin_navigate(app: &AppHandle, command: &Value) {
    let Some(url) = command.get("url").and_then(Value::as_str).and_then(|u| u.parse::<tauri::Url>().ok()) else {
        slog!("[shell] signin.navigate without a usable url");
        return;
    };
    let gen = command.get("gen").and_then(Value::as_u64).unwrap_or(0);
    let label = signin_label(gen);
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.navigate(url);
        return;
    }
    // Anything else still open is a superseded sign-in's window: never navigate into it.
    signin_close(app);
    let prefix = command.get("redirectPrefix").and_then(Value::as_str).unwrap_or("").to_string();
    let on_top = command.get("onTop").and_then(Value::as_bool).unwrap_or(false);

    let nav_app = app.clone();
    let nav_prefix = prefix.clone();
    let popup_app = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, label.clone(), WebviewUrl::External(url))
        .title("Sign in with Microsoft")
        .inner_size(520.0, 700.0)
        .focused(!no_focus())
        .always_on_top(on_top);
    // In the middle of the launcher; centred on the screen only when the launcher
    // is not on screen (a sign-in the game asked for, launcher in the tray).
    builder = match app.get_webview_window("main").filter(|w| w.is_visible().unwrap_or(false)) {
        Some(main) => match (main.outer_position(), main.outer_size(), main.scale_factor()) {
            (Ok(pos), Ok(size), Ok(scale)) => {
                let x = pos.x as f64 / scale + (size.width as f64 / scale - 520.0) / 2.0;
                let y = pos.y as f64 / scale + (size.height as f64 / scale - 700.0) / 2.0;
                builder.position(x, y)
            }
            _ => builder.center(),
        },
        None => builder.center(),
    };
    let built = builder
        // InPrivate: a fresh in-memory cookie jar every time, thrown away on close. This is the
        // whole point of the window - the system browser kept handing back the account the
        // person already had.
        .incognito(true)
        // The legacy client's redirect is never loaded: the code is taken from the URL and the
        // navigation cancelled. WebView2 reports redirects here too.
        .on_navigation(move |url| {
            if !nav_prefix.is_empty() && url.as_str().starts_with(&nav_prefix) {
                report_redirect(&nav_app, url.to_string(), gen);
                return false;
            }
            true
        })
        // Microsoft opens "Sign-in options" and help as popups. A popup would leave this jar; load
        // it here instead.
        .on_new_window(move |url, _features| {
            if !prefix.is_empty() && url.as_str().starts_with(&prefix) {
                report_redirect(&popup_app, url.to_string(), gen);
            } else if let Some(window) = popup_app.get_webview_window(&signin_label(gen)) {
                let _ = window.navigate(url);
            }
            tauri::webview::NewWindowResponse::Deny
        })
        .on_page_load(|window, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) && is_microsoft(payload.url()) {
                let _ = window.eval(HIDE_PAGE_CLOSE);
            }
        })
        .build();
    let window = match built {
        Ok(window) => window,
        Err(e) => {
            slog!("[shell] sign-in window failed: {e}");
            return;
        }
    };
    let close_app = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            crate::signflow::window_closed(&close_app, gen);
        }
    });
    slog!("[shell] sign-in window open (InPrivate)");
}

fn signin_close(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(SIGNIN_PREFIX) {
            let _ = window.destroy();
        }
    }
}
