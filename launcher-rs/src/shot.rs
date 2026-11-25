//! Capture mode: photograph the launcher window with a chosen page open, then exit.
//!
//!   SOUR_SHOT=<png>           write a capture here, then exit
//!   SOUR_SHOT_PAGE=<page>     `window.sour.showPage(page)` first
//!   SOUR_SHOT_TAB=<tab>       Settings / Cosmetics sub-tab
//!   SOUR_SHOT_DELAY_MS=<ms>   settle time before and after showPage (default 4000)
//!   SOUR_SHOT_AFTER_MS=<ms>   wait after the page step instead (default: the same delay)
//!   SOUR_SHOT_EXEC=<js>       one expression run in the page after showPage, e.g.
//!                             `sour.call('account.add')` - proves wiring, not just looks.
//!                             Development only: debug builds, or a launcher run from a checkout.
//!
//! Uses PrintWindow(PW_RENDERFULLCONTENT) on our own HWND, so it photographs THIS window's pixels
//! even when something sits over it, and never needs to raise or focus the window.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{Manager, WebviewWindow};

pub fn start_if_requested(window: &WebviewWindow) {
    let Ok(target) = std::env::var("SOUR_SHOT") else { return };
    let target = PathBuf::from(target);
    let page = std::env::var("SOUR_SHOT_PAGE").ok().filter(|p| !p.is_empty());
    let tab = std::env::var("SOUR_SHOT_TAB").ok().filter(|t| !t.is_empty());
    let delay = std::env::var("SOUR_SHOT_DELAY_MS").ok().and_then(|d| d.parse().ok()).unwrap_or(4000u64);
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay));
        if let Some(page) = &page {
            let _ = window.eval(format!("window.sour.showPage({});", serde_json::to_string(page).unwrap()));
            if let Some(tab) = &tab {
                let hook = if page == "Cosmetics" { "showCosmeticsTab" } else { "showSettingsTab" };
                let _ = window.eval(format!("window.sour.{hook}({});", serde_json::to_string(tab).unwrap()));
            }
        }
        // Runs arbitrary script in the page, so only for development: a debug build, or a launcher
        // started from a source checkout. An installed launcher ignores it.
        if let Ok(exec) = std::env::var("SOUR_SHOT_EXEC") {
            if !exec.is_empty() && (cfg!(debug_assertions) || crate::devbuild::is_dev_build()) {
                let _ = window.eval(exec);
            }
        }
        // SOUR_SHOT_AFTER_MS: a longer wait after the page step, e.g. for a launch to get going.
        let after = std::env::var("SOUR_SHOT_AFTER_MS").ok().and_then(|d| d.parse().ok()).unwrap_or(delay);
        std::thread::sleep(Duration::from_millis(after));
        match capture(&window, &target) {
            Ok((w, h)) => slog!("[shell] captured {w}x{h} to {}", target.display()),
            Err(e) => slog!("[shell] capture failed: {e}"),
        }
        window.app_handle().exit(0);
    });
}

#[cfg(windows)]
fn capture(window: &WebviewWindow, target: &Path) -> Result<(u32, u32), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    const PW_RENDERFULLCONTENT: u32 = 2;
    let raw = window.hwnd().map_err(|e| e.to_string())?.0 as *mut c_void;
    let hwnd = HWND(raw);
    let mut pixels;
    let (width, height);
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).map_err(|e| e.to_string())?;
        width = rect.right - rect.left;
        height = rect.bottom - rect.top;
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(memory, bitmap.into());
        let printed = PrintWindow(hwnd, memory, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
        SelectObject(memory, previous);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        pixels = vec![0u8; (width * height * 4) as usize];
        let rows = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        if !printed || rows == 0 {
            return Err(format!("PrintWindow={printed} rows={rows}"));
        }
    }
    // An undecorated Tauri window still carries Windows' invisible resize border, so the window
    // rect is ~8px bigger than what is drawn. Crop to the client area, so captures can be diffed
    // pixel for pixel.
    let (cx, cy, cw, ch) = unsafe {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
        let mut client = RECT::default();
        let mut origin = POINT::default();
        let mut outer = RECT::default();
        GetClientRect(hwnd, &mut client).map_err(|e| e.to_string())?;
        let _ = ClientToScreen(hwnd, &mut origin);
        GetWindowRect(hwnd, &mut outer).map_err(|e| e.to_string())?;
        (origin.x - outer.left, origin.y - outer.top, client.right, client.bottom)
    };
    let (cw, ch) = (cw.min(width - cx), ch.min(height - cy));
    let mut cropped = Vec::with_capacity((cw * ch * 4) as usize);
    for row in cy..cy + ch {
        let start = ((row * width + cx) * 4) as usize;
        cropped.extend_from_slice(&pixels[start..start + (cw * 4) as usize]);
    }
    let (mut pixels, width, height) = (cropped, cw, ch);
    // GDI gives BGRA with an undefined alpha; PNG wants RGBA, opaque.
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(target).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&pixels))
        .map_err(|e| e.to_string())?;
    Ok((width as u32, height as u32))
}

/// Linux: WebKitGTK photographs its own page (the visible region), so it works under any compositor -
/// Wayland included, where nothing outside the app may read a window's pixels.
#[cfg(target_os = "linux")]
fn capture(window: &WebviewWindow, target: &Path) -> Result<(u32, u32), String> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    let (tx, rx) = std::sync::mpsc::channel::<Result<(u32, u32), String>>();
    let target = target.to_path_buf();
    window
        .with_webview(move |webview| {
            let tx2 = tx.clone();
            webview.inner().snapshot(
                SnapshotRegion::Visible,
                SnapshotOptions::NONE,
                None::<&gio::Cancellable>,
                move |result| {
                    let saved = result.map_err(|e| e.to_string()).and_then(|surface| {
                        let image = cairo::ImageSurface::try_from(surface).map_err(|_| "not an image surface".to_string())?;
                        if let Some(parent) = target.parent() {
                            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                        let mut file = std::fs::File::create(&target).map_err(|e| e.to_string())?;
                        image.write_to_png(&mut file).map_err(|e| e.to_string())?;
                        Ok((image.width() as u32, image.height() as u32))
                    });
                    let _ = tx2.send(saved);
                },
            );
            drop(tx);
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(20)).map_err(|e| format!("no snapshot: {e}"))?
}

#[cfg(not(any(windows, target_os = "linux")))]
fn capture(_window: &WebviewWindow, _target: &Path) -> Result<(u32, u32), String> {
    Err("capture is not built for this platform".into())
}
