//! macOS: the red / yellow / green window buttons sit centred on the page's top bar.
//!
//! The page is drawn on a 1440 x 880 canvas and scaled to the window (`fit()` in app.js), so its 62 px top bar is
//! `62 * scale` points tall and its centre line moves with every resize. Tauri can only place the buttons once, when
//! the window is built, so they sat above the bar's centre on any window smaller than the canvas. Here the page
//! sends its scale (`window.macLights`), and the buttons are moved the way tao's own `inset_traffic_lights` moves
//! them: the title-bar container is made as tall as the bar and each button is centred in it. AppKit puts them back
//! on a resize or after fullscreen, so the window's Resized event re-applies the last scale.

use std::sync::Mutex;
use tauri::WebviewWindow;

/// The page's last scale; 0 = not told yet.
static SCALE: Mutex<f64> = Mutex::new(0.0);

/// Top bar height on the 1440 x 880 canvas (index.html `.top`).
const BAR_PX: f64 = 62.0;
/// Left edge of the close button, in window points.
pub const LEFT_PT: f64 = 16.0;

pub fn set_scale(window: &WebviewWindow, scale: f64) {
    if !(scale.is_finite() && scale > 0.05 && scale < 8.0) {
        return;
    }
    *SCALE.lock().unwrap_or_else(|p| p.into_inner()) = scale;
    apply(window);
}

/// Re-apply the last scale (after a resize, when AppKit may have laid the buttons out again).
pub fn apply(window: &WebviewWindow) {
    let scale = *SCALE.lock().unwrap_or_else(|p| p.into_inner());
    if scale <= 0.0 {
        return;
    }
    let w = window.clone();
    let _ = window.run_on_main_thread(move || place(&w, scale));
}

#[cfg(target_os = "macos")]
#[allow(unused_unsafe)]
fn place(window: &WebviewWindow, scale: f64) {
    use objc2_app_kit::{NSView, NSWindow, NSWindowButton};
    let Ok(ptr) = window.ns_window() else { return };
    if ptr.is_null() {
        return;
    }
    // SAFETY: Tauri hands back the live NSWindow of this webview window, and this runs on the main thread (the
    // same calls as tao's inset_traffic_lights).
    unsafe {
        let ns_window: &NSWindow = &*(ptr as *const NSWindow);
        let (Some(close), Some(mini), Some(zoom)) = (
            ns_window.standardWindowButton(NSWindowButton::CloseButton),
            ns_window.standardWindowButton(NSWindowButton::MiniaturizeButton),
            ns_window.standardWindowButton(NSWindowButton::ZoomButton),
        ) else {
            return;
        };
        let Some(holder) = close.superview() else { return };
        let Some(container) = holder.superview() else { return };
        let button = NSView::frame(&close);
        let spacing = NSView::frame(&mini).origin.x - button.origin.x;
        let bar = (BAR_PX * scale).max(button.size.height + 4.0);
        let mut frame = NSView::frame(&container);
        frame.size.height = bar;
        frame.origin.y = ns_window.frame().size.height - bar;
        container.setFrame(frame);
        // AppKit coordinates start at the bottom of the buttons' own view: centre each on the bar's middle line.
        let inner = NSView::frame(&holder).size.height.min(bar);
        let y = ((inner - button.size.height) / 2.0).round();
        for (i, b) in [close, mini, zoom].into_iter().enumerate() {
            let mut origin = NSView::frame(&b).origin;
            origin.x = LEFT_PT + i as f64 * spacing;
            origin.y = y;
            b.setFrameOrigin(origin);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn place(_window: &WebviewWindow, _scale: f64) {}
